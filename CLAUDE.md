# CLAUDE.md

本项目的开发规范以 `AGENTS.md` 为唯一来源（Claude Code 与其它 AI 共用）。

@AGENTS.md

## 快速提示

- 构建/测试/安装：`bash build.sh`
- 工具链首次安装：`bash toolchain/setup.sh`
- 本机默认不链接插件（日常从插件市场安装）；要本地验证先把 `plugin/` 写进
  `links.json` 链接，链接后构建会自动重载。同一个 id 不能同时链接和从市场安装。
- 核心必须是 Rust `wasm32-wasip2`；不要用 Python / componentize-py（会超过
  宿主 32 个 core instance 的限制）。
- 改动完成后更新 `plugin/plugin.toml` 的版本与 `change-notes`。
- **改完必须执行 `bash ship.sh "<提交信息>"`**：自动构建、测试、提交，
  并推送 `main` 与 `master`。不允许只改不提交、只提交不推送。推送失败要如实报告。
