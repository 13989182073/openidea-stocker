# Stocker for OpenIDEA

OpenIDEA 版自选行情侧边栏，移植自 IntelliJ 插件 Stocker
（https://github.com/WhiteVermouth/intellij-investor-dashboard，Apache-2.0）。

## 入口

左侧工具窗口 **Stocker**（侧栏折叠时点趋势线图标）。底部是四个大盘指数；顶部有 ＋添加 / 管理 / ⚙设置；右键行可设置持仓、重命名或移除。截图见 GitHub README。

## 功能

- A 股、港股、美股、加密货币自选行情
- 实时价、涨跌、涨幅、今开、昨收、最高、最低、成交量、成交额、更新时间
- 代码 / 名称 / 拼音搜索，添加与批量移除，上移下移排序
- 表头点击排序（升序 → 降序 → 取消）
- 持仓成本与数量，自动计算市值、总盈亏、今日盈亏
- 红涨绿跌 / 绿涨红跌 / 不着色切换
- 中文 / English 界面切换；英文界面可把中文股票名显示为拼音（如 GuiZhouMaoTai）
- 刷新间隔 1–300 秒，手动刷新
- 数据源可在腾讯行情与新浪行情之间切换（新浪需要 Referer，作为备用）

## 使用

打开左侧 **Stocker** 工具窗口。首次使用会预置上证指数、深证成指、创业板指。
右上角 `＋ 添加` 搜索股票，`管理` 调整顺序，`⚙` 修改数据源、刷新间隔、配色和显示列。
右键某一行可设置持仓成本、重命名、打开行情页或移除。

## 权限

插件需要 `storage`（保存自选与设置）和以下网络权限：

- `net:qt.gtimg.cn`、`net:smartbox.gtimg.cn`（腾讯行情与搜索）
- `net:hq.sinajs.cn`、`net:suggest3.sinajs.cn`（新浪备用行情与搜索）

## 反馈

- GitHub Issues：https://github.com/13989182073/openidea-stocker/issues
- 邮箱：luck-one@qq.com

## 开发

插件核心是 Rust（`rust/`），编译为 `wasm32-wasip2` 组件；界面是纯 HTML/JS。
工具链已随仓库放在 `toolchain/`（Rust 1.100.1 gnullvm，无需 Visual Studio / MinGW）。

```bash
./build.sh          # 跑单元测试 + 构建 wasm 并覆盖 plugin/dist/plugin.wasm
```

日常使用从插件市场安装；本地开发时把 `plugin/` 写进 `links.json` 链接到 OpenIDEA，修改后 IDE 会自动重载。同一个插件 id 不能同时链接和从市场安装。
不要在插件核心使用 Python（`componentize-py` 的 CPython 组件有 138 个 core
instance，超过 OpenIDEA 的 32 上限，会被宿主直接禁用）。
