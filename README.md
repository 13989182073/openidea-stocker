# Stocker for OpenIDEA

OpenIDEA 侧边栏自选行情插件，移植自 IntelliJ 插件 **Stocker**
（[intellij-investor-dashboard](https://github.com/WhiteVermouth/intellij-investor-dashboard)，Apache-2.0）。

## 功能

- A 股、港股、美股、加密货币；腾讯行情为主，新浪行情备用
- 代码 / 名称 / 拼音搜索，添加、批量移除、上移下移
- 现价、涨跌、涨幅、今开、昨收、最高、最低、成交量、成交额、更新时间
- 表头三态排序；自定义显示列
- 底部大盘指数条：上证 / 深成 / 创业 / 科创（简称，随行情刷新）
- 持仓成本与数量，自动计算市值、总盈亏、今日盈亏
- 红涨绿跌 / 绿涨红跌 / **不着色** 三种配色
- 刷新间隔 **1–300 秒**，暂停 / 继续，后台自动停止轮询
- **中文 / English 界面**；英文界面可把中文股票名显示为拼音
- 自选、持仓、设置持久化（插件 storage）

## 权限说明

插件只申请以下能力，均为行情展示和本地设置所必需：

| 能力 | 用途 |
|---|---|
| `storage` | 保存自选、持仓成本/数量、显示列、刷新间隔、语言等设置；不联网、不读文件 |
| `net:qt.gtimg.cn` | 腾讯行情报价（A 股 / 港股 / 美股 / 指数），默认数据源 |
| `net:smartbox.gtimg.cn` | 腾讯股票搜索建议，用于“添加自选”按代码/名称/拼音搜索 |
| `net:hq.sinajs.cn` | 新浪行情报价，作为腾讯失败时的备用源，以及加密货币行情 |
| `net:suggest3.sinajs.cn` | 新浪股票搜索建议，配合新浪数据源使用 |

不申请 `process:`、`fs.*`、`editor.*`、`ide.commands` 等高风险能力；所有请求仅通过
HTTPS 访问上述固定域名。

## 仓库

- Gitee（主仓库）：https://gitee.com/luck_one/openidea-stocker
- GitHub（镜像 / 上架用）：https://github.com/13989182073/openidea-stocker

每次改动通过 `bash ship.sh "..."` 同时推送两边的 `main` 和 `master`。

插件 id 已从开发期的 `local.stocker` 改为上架用的 `luckone.stocker`。从旧 id 升级时执行一次
`bash tools/migrate-id.sh` 迁移自选与设置，然后在 `设置 › 插件` 重新授权一次。

## 仓库结构

```
plugin/                 ← 链接给 OpenIDEA 的插件包（plugin.toml + web/ + dist/plugin.wasm）
rust/                   ← 插件核心（Rust，编译为 wasm32-wasip2）
  src/lib.rs            ← 全部核心逻辑：行情、搜索、状态、消息处理
  Cargo.lock            ← 锁定依赖，保证可复现构建
vendor/openidea-plugin/ ← 从 OpenIDEA v0.1.59 引入的 Rust SDK（Apache-2.0）
tests/fixtures/         ← 行情/搜索接口的真实响应样本（GBK）
toolchain/setup.sh      ← 安装便携 Rust 工具链（不需要 Visual Studio / MinGW）
build.sh                ← 跑测试 + 编译 + 覆盖 plugin/dist/plugin.wasm
```

## 构建 / 测试

```bash
./build.sh
```

会依次执行：

1. `cargo test`（使用 SDK 的 mock host，覆盖行情解析、搜索、增删、排序、配置、拼音等）；
2. `cargo build --release --target wasm32-wasip2`；
3. 把产物复制到 `plugin/dist/plugin.wasm`。

OpenIDEA 监听 `plugin/` 目录，构建完成后会自动重载插件；如果没生效，在
`设置 › 插件` 里点 **重启** 或 **从磁盘重新加载**。

### 新机器第一次构建设置

仓库不提交工具链二进制（约 1.5 GB）。第一次使用先运行：

```bash
bash toolchain/setup.sh
bash build.sh
```

`setup.sh` 会从 USTC 镜像下载 Rust 1.100.1 gnullvm + `wasm32-wasip2` 标准库，
解压到 `toolchain/rust/`，并写好 cargo 镜像 / 链接器配置。也可以修改 `BASE`
环境变量换源。

## 让 OpenIDEA 使用它

插件通过 **链接文件夹** 的方式加载，不需要打包、签名或安装：

1. 在 OpenIDEA 的插件目录写入/合并 `links.json`（Windows 默认
   `%APPDATA%\ai.l0ng.openidea\plugins\links.json`）：

   ```json
   {
     "paths": ["D:\\code\\openidea-stocker\\plugin"]
   }
   ```

2. 打开 `设置 › 插件`，在 **为开发而链接** 分组里找到 **Stocker**，点
   **查看权限…** → **允许**（storage + 4 个行情域名）。
3. 打开左侧 **Stocker** 工具窗口。

权限按文件夹授权，之后改代码、重新构建不会再次要求授权。换机器/换路径时，
更新 `links.json` 并重新授权即可。

## 重要限制（改代码前必读）

- **不要用 `componentize-py` / Python 实现核心**。CPython 组件内部有 138 个
  core instance，超过 OpenIDEA 宿主的硬限制（32），插件会在实例化时被禁用。
  Rust 版目前是 24 个，留有余量。
- 插件 API 为 **1.22**，manifest 的 `engines.openidea = "^1.22"` 与 SDK/WIT
  版本必须匹配；升级 API 时要同时更新 `vendor/openidea-plugin`。
- 网页视图运行在沙箱 iframe 中：**没有网络、Cookie、localStorage，也没有 IDE
  API**，只能通过 `window.openidea.postMessage` / `onMessage` 与 Rust 核心通信。
  所有网络和持久化都必须走 Rust 侧的 host 函数。
- 新增网络域名要同时改 `[capabilities]` 与 `[capabilities.reasons]`，否则
  `net.fetch` 会返回 `denied`。
- 插件运行在受限 wasm 环境：单次调用 5 秒超时、256 MiB 内存、无文件/网络/
  环境变量直连。

## 上架插件市场

插件市场通过社区登记仓库 `l0ng-ai/openidea-plugins` 上架，当前已改为发布者 id
`luckone.stocker`，并附带 GitHub Actions 自动签名/发版流程。完整步骤、私钥配置和
登记文件模板见 **[marketplace/README.md](marketplace/README.md)**。

## 开发说明

给 AI 或新同事的详细改动指南见 **[AGENTS.md](AGENTS.md)**（Claude Code 通过
`CLAUDE.md` 自动加载同一份规则）。里面包含：

- 页面 ↔ 核心的消息协议
- 持久化状态结构
- 常见改动配方（加列、改文案、换数据源、加设置项）
- 调试方法、版本与提交规范

## 许可证与出处

- 本插件：Apache-2.0，见 `plugin/LICENSE` 与 `plugin/NOTICE`。
- Stocker 原作：Zihan Ma，Apache-2.0。
- OpenIDEA 插件 API / Rust SDK：OpenIDEA 项目，Apache-2.0，
  见 `vendor/openidea-plugin/NOTICE.md`。

OpenIDEA 与 IntelliJ IDEA 分属各自权利人，本项目与 JetBrains 无关。
