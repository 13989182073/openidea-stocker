# AGENTS.md

Stocker for OpenIDEA 的开发规范。改代码、加功能、排查问题都按本文执行。

---

## 零、强制规则：改完必须自动提交并推送（MUST）

**这是硬性要求，不是建议。** 任何一次对仓库的改动——代码、界面、图标、配置、文档、
测试、依赖——在自测通过后，执行改动的 LLM **必须立即**完成下面的闭环，不得停在
“改完但没提交”“只提交没推送”的状态：

1. 行为有变化时，更新 `plugin/plugin.toml` 的 `version` 与 `change-notes`
   （语义化版本；`rust/Cargo.toml` / `Cargo.lock` 同步）。
2. 运行 **`bash ship.sh "<提交信息>"`**。脚本会依次：
   - 跑 `bash build.sh`（单元测试 + 编译 wasm + 安装到 `plugin/dist`）；
   - `git add -A` 并提交；
   - 推送 `main` 和 `master` 到 **Gitee（origin）** 和 **GitHub（github）** 两个远端。
3. 确认 `git status` 干净，`main` 与 `master` 在两个远端都指向同一个提交。
4. 在回复里给出 commit hash、版本号、测试结果和推送结果。

**禁止事项：**

- 禁止只改文件不提交；
- 禁止只提交不推送；
- 禁止只推 `main` 不推 `master`（两边版本会不一致）；
- 禁止 `git push -f` / 改写已推送的历史；
- 禁止提交 `rust/target/`、`toolchain/rust|dl|unpacked|cargo-home/`、日志、临时文件；
- 推送失败（网络/鉴权/远端拒绝）时，**必须立即如实报告**失败原因和本地 commit hash，
  不得静默重试或假装成功。

**例外**：用户明确说“先别提交/先别推送”时，遵从用户指令，并在回复中说明改动仍在
工作区、尚未提交。

---

## 一、项目是什么

- 一个 OpenIDEA 插件：左侧工具窗口显示 A 股 / 港股 / 美股 / 加密货币自选行情。
- 核心是 **Rust**，编译成 `wasm32-wasip2` 组件；界面是 `plugin/web/index.html`
  里的纯 HTML/CSS/JS。
- 移植自 IntelliJ 插件 Stocker（Apache-2.0）。插件 API 与 Rust SDK 来自
  OpenIDEA v0.1.59。

### 目录

| 路径 | 作用 |
|------|------|
| `plugin/plugin.toml` | 插件清单：id、版本、能力、命令、视图、入口 wasm |
| `plugin/web/index.html` | 全部界面与页面逻辑（含中英文 I18N） |
| `plugin/description.md`、`plugin/description.en.md` | 插件概览（中文默认 / 英文）；索引里的 `description` 与 `descriptionLocales` |
| `plugin/dist/plugin.wasm` | 构建产物；OpenIDEA 直接加载它 |
| `rust/src/lib.rs` | 核心逻辑：行情抓取/解析、搜索、状态、消息处理 |
| `rust/Cargo.toml` | 依赖与 release 配置 |
| `vendor/openidea-plugin/` | 引入的 OpenIDEA Rust SDK（不要随手改；升级时整体替换） |
| `tests/fixtures/` | 腾讯/新浪真实响应样本（GBK 编码），单元测试用 |
| `toolchain/setup.sh` | 安装便携 Rust 工具链 |
| `build.sh` | 测试 + 编译 + 安装到 `plugin/dist` |

---

## 二、构建、测试、安装

```bash
# 第一次（当前机器已装好，可跳过）
bash toolchain/setup.sh

# 每次改动后
bash build.sh
```

`build.sh` 做三件事：

1. `cargo test --manifest-path rust/Cargo.toml`（mock host，纯本地）
2. `cargo build --release --target wasm32-wasip2`
3. 原子替换 `plugin/dist/plugin.wasm`

如果 `plugin/` 已链接到 OpenIDEA（`links.json`），IDE 会监听该目录，构建完自动重载；
没生效时让用户到 `设置 › 插件` 点 **重启** / **从磁盘重新加载**。**本机默认不链接**
（日常从插件市场安装），要本地验证就先链接；同一个 id 不能同时链接和从市场安装。

**验证要求**：改了审核类逻辑（行情解析、消息处理、配置、搜索）必须补/跑
`cargo test`；改了界面至少用 `node --check` 检查页面脚本语法。汇报时说清楚
跑了什么、结果如何，不要只写"已修复"。

---

## 三、硬性约束（踩过坑，勿违反）

1. **不要用 Python / componentize-py 实现核心**。
   CPython 组件有 138 个 core instance，OpenIDEA 宿主硬限制 32，插件会被
   直接禁用（报 `instance count too high at 33`）。Rust 版 24 个，留有余量；
   新增依赖时留意不要引入大量嵌套 wasm 实例。
2. **页面没有网络 / 存储 / IDE API**。
   网页视图是 sandbox iframe，只能 `window.openidea.postMessage` 与
   `onMessage` 通信。所有行情请求、持久化、打开浏览器都必须经 Rust 核心。
3. **能力必须声明**。
   新增 `net:<host>` 要同时写进 `plugin.toml` 的 `[capabilities].required` 和
   `[capabilities.reasons]`，否则 `host::fetch` 返回 `denied`。不要申请用不到
   的能力（`process:`、`fs.*`、`editor.*` 等）。
4. **API 版本对齐**。
   `engines.openidea = "^1.22"` 必须与 `vendor/openidea-plugin`、WIT 版本一致。
   升级 OpenIDEA 时整体替换 SDK 目录并改 manifest，不要只改版本号。
5. **单次调用限制**：5 秒墙钟、256 MiB 内存、无直接文件/网络访问。网络请求
   `timeout_ms` 不要超过 4000；大批量自选要分批（当前每批 40 只）。
6. **不要破坏已存数据**。状态存在 `stocker.state.v1`，老版本升级要能读旧 JSON；
   新增字段必须有 `#[serde(default)]`。
7. **许可证**：保持 Apache-2.0，保留 `plugin/NOTICE` 与
   `vendor/openidea-plugin/NOTICE.md` 的出处说明。

---

## 四、架构与数据流

```
OpenIDEA WebView (plugin/web/index.html)
        │  openidea.postMessage(JSON)
        ▼
Rust: Views::handle → ViewEvent::Message → Stocker::on_message
        │
        ├─ host::fetch           HTTPS 行情 / 搜索（受 capability 限制）
        ├─ host::storage         get / set 持久化
        ├─ host::open_url        打开行情页
        └─ host::post_view_message(JSON)
        ▼
WebView onMessage → applySnapshot / renderSuggest / toast / ui
```

### 页面 → 核心消息

| type | 字段 | 作用 |
|------|------|------|
| `ready` | — | 页面加载完成；核心刷新行情并回快照 |
| `refresh` | — | 手动/定时刷新 |
| `search` | `query` | 搜索代码/名称/拼音，回 `suggest` |
| `add` | `symbol`/`input`, 可选 `name` | 校验行情后加入自选 |
| `remove` | `symbols[]` | 移除自选及持仓 |
| `order` | `symbols[]` | 调整顺序，清除排序状态 |
| `sort` | `column`, `desc` | 持久化排序 |
| `config` | `patch{provider,intervalSec,colorPattern,columns,language,pinyinNames,showIndices,showIndexPoints}` | 修改设置 |
| `position` | `symbol`, `cost`, `qty`（字符串） | 设置/清除持仓 |
| `rename` | `symbol`, `name` | 自定义名称，空串恢复原名 |
| `open` | `symbol` | 在浏览器打开行情页 |
| `ui-ack` | — | 页面已消费核心主动弹出的面板指令 |

### 核心 → 页面消息

| type | 字段 | 作用 |
|------|------|------|
| `snapshot` | `rows`, `indices`, `config`, `positions`, `error`, `message` | 完整状态；`indices` 是底部四个大盘指数 |
| `suggest` | `query`, `items[]` | 搜索结果 |
| `toast` | `level`, `message` | 轻提示 |
| `ui` | `action` (`add`/`manage`/`settings`) | 命令面板要求页面打开对应面板 |

### 状态（storage key `stocker.state.v1`）

```json
{
  "provider": "tencent",
  "intervalSec": 10,
  "colorPattern": "redUp",
  "columns": ["code", "name", "price", "percent", "change"],
  "watchlist": [{"symbol": "sh600519", "market": "AShare", "customName": null}],
  "positions": {"sh600519": {"cost": 1500.0, "qty": 100}},
  "sort": {"column": "percent", "desc": true},
  "language": "zh",
  "pinyinNames": false,
  "showIndices": true,
  "showIndexPoints": true
}
```

- 行情符号统一为：`sh600519` / `sz000001` / `bj430047` / `hk00700` /
  `gb_aapl` / `btc_btcbtcdollar`。
- `colorPattern`：`redUp` / `greenUp` / `none`。
- `language`：`zh` / `en`。
- `showIndices` / `showIndexPoints`：底部指数条与具体点位的开关，默认 `true`；旧状态
  缺字段时按 `true` 处理。
- 腾讯一次可批量取多只；新浪需要 `Referer: https://finance.sina.com.cn`。

---

## 五、常见改动配方

### 1. 改界面文案 / 加语言

- 所有文案在 `plugin/web/index.html` 顶部的 `I18N.zh` / `I18N.en`。
- 新增 key 两个语言都补；页面里用 `t("key")`，带参数用 `tf("key", arg)`。
- 核心弹出的 toast（添加成功、错误）在 Rust 的 `tr(zh, en)` 里，改
  `Stocker::tr` 的调用文本。
- 静态 HTML 里的初始中文只影响首帧，`applyLanguage()` 会在首个快照后覆盖。
- 插件概览是 `plugin/description.md`（中文默认）和 `plugin/description.en.md`（英文），
  由清单的 `description-file` 引用；清单里的 `description` 只是简短回退文案。
- 市场搜索是**不区分大小写的子串匹配**，范围：名称、id、概览（含各语言版本）、作者。
  改文案时把用户会搜的词原样留在概览里（如 股票、行情、自选、A股、港股、美股、
  stock、quotes、watchlist）；`A股`、`1秒` 这类词中间不能加空格，否则搜不到。

### 2. 加一列

1. `rust/src/lib.rs`：`COLUMNS` 加 id；需要新数据就在 `Quote`/`Row` 里加字段，
   在 `parse_sina` / `parse_tencent` 里填值（Rust 字段用 snake_case，
   `#[serde(rename_all = "camelCase")]` 会转成页面要的 camelCase）。
2. `plugin/web/index.html`：`COLUMNS` 加 `{ id, labelKey, numeric... }`，
   `I18N` 两份加标签，`cellValue` / `sortValue` 加取值逻辑。
3. 改 `DEFAULT_COLUMNS`（如果希望默认显示）。
4. 跑 `bash build.sh`，确认旧状态的 `columns` 仍能过滤（`sanitize` 已处理）。

### 3. 换 / 加数据源

- 常量在 `rust/src/lib.rs` 顶部（`*_HOST`）。
- 新数据源要加 `net:<host>` 能力。
- 解析函数返回 `BTreeMap<String, Quote>`；保持符号统一格式。
- 加真实响应样本到 `tests/fixtures/`，补解析单元测试。

### 4. 加设置项

1. `State` 加字段（`#[serde(default)]`，必要时 rename 成 camelCase）。
2. `sanitize` 校验取值范围。
3. `on_message` 的 `"config"` 分支接收 patch。
4. `snapshot` 的 `config` 里回传。
5. 页面 `DEFAULTS` / `applySnapshot` / 设置面板控件的 `onchange` patch 同步（设置即时生效，没有保存按钮）。

### 5. 改拼音名称

- `to_pinyin_name()`：逐字转拼音、首字母大写、拼接；非中文原样保留。
- 页面显示优先级：自定义名称 > 拼音（开关打开时）> 原始名称。

---

## 六、调试

- **IDE 日志**：`%LOCALAPPDATA%\ai.l0ng.openidea\logs\openidea.<date>.log`。
  插件加载失败、实例超限、权限拒绝都会在这里。
- **插件状态**：`%APPDATA%\ai.l0ng.openidea\plugins\`
  - `grants.json`：授权记录（按链接路径）
  - `links.json`：链接的插件目录
  - `.data/luckone.stocker/storage/`：插件持久化（二进制前缀 + JSON）
  - `.cache/components/`：编译缓存
- **查看 wasm 实例数**（改核心后如需确认）：
  ```bash
  wasm-tools print plugin/dist/plugin.wasm > /tmp/p.wat
  # 数 (core instance 的出现次数，必须 < 32
  ```
- **页面无网络**：不要试图在 JS 里 `fetch`；请求必须走 Rust。

---

## 七、版本与提交（必须闭环）

- 改功能后同步更新 `plugin/plugin.toml` 的 `version` 和 `change-notes`
  （语义化版本：修 bug / 兼容性 → patch，新功能 → minor）。
- `rust/Cargo.toml` 的版本同步更新；`Cargo.lock` 随构建更新并一起提交。
- 纯文档/注释改动不强制升版本，但仍要提交并推送。
- 提交信息用 Conventional Commits，中文描述，例如：

  ```
  feat(界面): 新增英文界面与股票名称拼音显示
  fix(行情): 修复港股名称在腾讯源下解析错位
  docs(开发): 补充 AI 改动指南与工具链安装步骤
  ```

- **统一用 `bash ship.sh "<提交信息>"` 完成构建、测试、提交、推送**。
  它等价于下面这组命令，不要漏掉任何一步：

  ```bash
  bash build.sh
  git add -A
  git commit -m "<type>(<scope>): <summary>" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"
  git push origin main          # Gitee
  git push github main          # GitHub 镜像
  git push origin main:master
  git push github main:master
  git status --short
  ```

- 不要提交：`rust/target/`、`toolchain/rust|dl|unpacked|cargo-home/`、
  日志、临时脚本。`.gitignore` 已覆盖。
- 提交前必须 `bash build.sh` 通过；只改界面时至少 `node --check` 页面脚本。

### 7.1 发布到社区插件市场（AI 全程操作，不需要用户点网页）

`bash ship.sh` 之后继续完成下面几步。GitHub token 从本机 git 凭据管理器读取，
用于 GitHub API；签名私钥不在仓库里，`.oiplugin` 由 GitHub Actions 用
`PUBLISHER_KEY` 自动签名。

1. **打 tag 并推送**（tag 必须等于 `plugin.toml` 的 `version`）：

   ```bash
   VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' plugin/plugin.toml | head -1)
   git tag "v$VERSION"
   git push github "v$VERSION"
   ```

   GitHub Actions `release.yml` 会跑测试、编译、签名，并创建 Release。

2. **等待并校验签名包**（网络偶尔重置，用 15 秒间隔重试）：

   ```bash
   BASE="https://github.com/13989182073/openidea-stocker/releases/download/v$VERSION"
   curl -fsSL -o "/tmp/luckone.stocker-$VERSION.oiplugin" "$BASE/luckone.stocker-$VERSION.oiplugin"
   curl -fsSL -o /tmp/SHA256SUMS.txt "$BASE/SHA256SUMS.txt"
   sha256sum "/tmp/luckone.stocker-$VERSION.oiplugin"   # 必须与 SHA256SUMS 一致
   unzip -p "/tmp/luckone.stocker-$VERSION.oiplugin" plugin.toml | head -8  # 核对版本/change-notes
   ```

3. **更新本仓库的登记信息**：`marketplace/plugins/luckone.stocker.toml` 追加（保留旧
   版本）`[[versions]]`，`marketplace/README.md` 状态表补一行，然后 `bash ship.sh`。

4. **更新登记仓库**。本地 clone（如不存在先 clone）：

   ```bash
   # D:\code\openidea-plugins-registry
   # origin   = https://github.com/13989182073/openidea-plugins.git
   # upstream = https://github.com/l0ng-ai/openidea-plugins.git
   git fetch upstream
   git checkout -b "add-luckone-stocker-$VERSION" upstream/main   # 已有分支则直接切换
   # 在 plugins/luckone.stocker.toml 追加同一个 [[versions]]
   git add plugins/luckone.stocker.toml
   git commit -m "Add luckone.stocker $VERSION"
   git push origin "add-luckone-stocker-$VERSION"
   ```

5. **创建 / 更新 PR**（token 只在 shell 变量里，禁止 `echo`、写文件或提交）：

   ```bash
   token=$(printf 'protocol=https\nhost=github.com\n\n' | git credential fill | sed -n 's/^password=//p')
   # 新建 PR：
   curl -s -X POST -H "Authorization: Bearer $token" \
     -H "Accept: application/vnd.github+json" \
     https://api.github.com/repos/l0ng-ai/openidea-plugins/pulls \
     -d '{"title":"Add luckone.stocker '"$VERSION"'","head":"13989182073:add-luckone-stocker-'"$VERSION"'","base":"main","body":"..."}'
   # 已有 PR：PATCH /pulls/<number> 改 title/body；
   # 评审线程回复：POST /issues/<number>/comments。
   ```

   - 外部贡献者 token 调 `requested_reviewers` 会返回 404，这是权限限制；在 PR
     评论里说明“已修复并发布新版本，请复审”即可，必要时让用户点网页上的
     **Re-request review**。
   - 登记仓库合并后索引重建，OpenIDEA 约一小时内并入市场；用户可在
     `设置 › 插件` 齿轮菜单点 **重新扫描插件**。

**密钥红线**：`.secrets/`、`publisher.key`、`.env`、GitHub token 一律不得写入
仓库或聊天；`.gitignore` 已覆盖 `.secrets/`、`publisher.key`、`.env`、
`.openidea/`、`.release-tmp/`。`marketplace/publishers/luckone.toml` 里的公钥
可以提交。

---

## 八、给 AI 的工作方式

1. 先读本文和 `README.md`，再读要改的代码；不要凭记忆改 API。
2. 保持最小改动，不要顺手重构整个文件。
3. 改 Rust 核心 → 跑 `bash build.sh`（含测试）；改页面 → 检查 JS 语法。
4. 涉及行情/状态/消息协议时，补单元测试或至少说明手工验证方式。
5. 汇报必须如实：改了什么、跑了什么、结果如何、哪里没验证。
6. 不要改 `vendor/openidea-plugin/`，除非明确要求升级 SDK。
7. 不要引入 Python、Node 运行时到插件核心；核心只能是 Rust wasm。
8. **改完必须 `bash ship.sh "..."` 自动提交并推送 main + master**；
   不允许把改动留在工作区或只提交不推送。推送失败要如实报告。
9. **发版与上架全程由 AI 操作**：按 §7.1 打 tag、等签名包、更新登记仓库和 PR。
   GitHub token 从本机 git 凭据管理器读取；只有平台权限限制（如
   `requested_reviewers` 返回 404）才请用户点网页。
