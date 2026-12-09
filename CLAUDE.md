# CLAUDE.md

本项目的开发规范以 `AGENTS.md` 为唯一来源（Claude Code 与其它 AI 共用）。

@AGENTS.md

## 快速提示

- 构建/测试/安装：`bash build.sh`
- 工具链首次安装：`bash toolchain/setup.sh`
- 插件已通过 `links.json` 链接到 OpenIDEA，构建后自动重载。
- 核心必须是 Rust `wasm32-wasip2`；不要用 Python / componentize-py（会超过
  宿主 32 个 core instance 的限制）。
- 改动完成后更新 `plugin/plugin.toml` 的版本与 `change-notes`。
