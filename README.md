# Stocker for OpenIDEA

OpenIDEA 侧边栏自选行情插件，移植自 IntelliJ 插件 **Stocker**
（[intellij-investor-dashboard](https://github.com/WhiteVermouth/intellij-investor-dashboard)，Apache-2.0）。

## 功能

- A 股、港股、美股、加密货币；腾讯行情为主，新浪行情备用
- 代码 / 名称 / 拼音搜索，添加、批量移除、上移下移
- 现价、涨跌、涨幅、今开、昨收、最高、最低、成交量、成交额、更新时间
- 表头三态排序；自定义显示列
- 底部大盘指数条：上证 / 深成 / 创业 / 科创，显示具体点位与涨跌幅（可在设置中关闭或只留涨跌幅）
- 持仓成本与数量，自动计算市值、总盈亏、今日盈亏
- 红涨绿跌 / 绿涨红跌 / **不着色** 三种配色
- 刷新间隔 **1–300 秒**，暂停 / 继续，后台自动停止轮询
- **中文 / English 界面**；英文界面可把中文股票名显示为拼音
- 自选、持仓、设置持久化（插件 storage）

## 在哪里找到它

Stocker 是**左侧工具窗口**（侧栏折叠时点趋势线图标打开）：

![Stocker 面板](docs/images/stocker_panel.png)

- 顶部工具栏：刷新 / 暂停 / ＋添加 / 管理 / ⚙设置
- 底部指数条：上证 / 深成 / 创业 / 科创，点击可打开行情页
- 右键某一行：设置持仓、重命名、打开行情页、从自选移除
- ⚙设置里可改：数据源、刷新间隔（1–300 秒）、涨跌配色、显示列、中英文、拼音名称、大盘指数条与点位开关
- 首次打开默认显示上证指数、深证成指、创业板指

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

## 反馈

- GitHub Issues：https://github.com/13989182073/openidea-stocker/issues
- 邮箱：luck-one@qq.com

## 仓库

- Gitee（主仓库）：https://gitee.com/luck_one/openidea-stocker
- GitHub（镜像 / 上架用）：https://github.com/13989182073/openidea-stocker

每次改动通过 `bash ship.sh "..."` 同时推送两边的 `main` 和 `master`。

插件 id 已从开发期的 `local.stocker` 改为上架用的 `luckone.stocker`。从旧 id 升级时执行一次
`bash tools/migrate-id.sh` 迁移自选与设置，然后在 `设置 › 插件` 重新授权一次。

## 仓库结构

```
plugin/                 ← 插件包（plugin.toml + web/ + dist/plugin.wasm）
  description.md        ← 插件概览（中文默认）
  description.en.md     ← 插件概览（英文）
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

如果 `plugin/` 已链接到 OpenIDEA（见下文“让 OpenIDEA 使用它”），IDE 会监听该目录，
构建完成后自动重载；没生效时在 `设置 › 插件` 里点 **重启** 或 **从磁盘重新加载**。
未链接时构建只更新仓库里的产物，需要发版后从市场更新。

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

两种方式二选一。同一个插件 id 不能同时以两种方式存在，否则从市场安装会被拒绝
（`a development plugin with id "luckone.stocker" is loaded from …`）。

**日常使用：从插件市场安装**

`设置 › 插件 › 插件市场`，搜索 `Stocker`（或 `股票` / `行情` / `stock`），安装
`luckone.stocker`，在权限弹窗里点 **允许**。索引每天自动刷新，也可以在齿轮菜单点
**重新扫描插件**。

**本地开发：链接文件夹**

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

链接状态下 IDE 监听 `plugin/` 目录，重新构建后自动重载；权限按文件夹授权，不会
反复弹窗。要回到市场版，先删掉 `links.json` 里的路径（或在插件页取消链接），重新
打开 `设置 › 插件`，再从市场安装。自选和设置按插件 id 存储，两种方式共用。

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

## 搜索关键词

股票、股市、股市行情、股票行情、股票市场、证券市场、炒股、股民、行情、自选股、
A股、港股、美股、加密货币、大盘指数、上证指数、深证成指、创业板、科创板、
实时行情、K线、持仓、盈亏、涨跌、股票代码、拼音搜索、看盘、盯盘、投资、证券、
侧边栏、中英文界面。

Stock quotes, stock market, stock ticker, equities, shares, stock trading,
stock investor, watchlist, A-shares, Hong Kong stocks, US stocks, crypto,
market indices, Shanghai Composite, Shenzhen Component, ChiNext, STAR Market,
real-time quotes, portfolio, P&L, gainers, losers, pinyin search,
ticker symbol, investing, trading, sidebar, bilingual.

## 许可证与出处

- 本插件：Apache-2.0，见 `plugin/LICENSE` 与 `plugin/NOTICE`。
- Stocker 原作：Zihan Ma，Apache-2.0。
- OpenIDEA 插件 API / Rust SDK：OpenIDEA 项目，Apache-2.0，
  见 `vendor/openidea-plugin/NOTICE.md`。

OpenIDEA 与 IntelliJ IDEA 分属各自权利人，本项目与 JetBrains 无关。
