# OpenIDEA 安装包

这里存放构建/运行本插件所依赖的 OpenIDEA 安装包，方便仓库自包含、离线安装。

| 项目 | 值 |
|------|----|
| 文件 | `OpenIDEA_0.1.59_x64_en-US.msi` |
| 版本 | OpenIDEA 0.1.59 |
| 平台 | Windows x64 |
| 安装器语言 | en-US（安装向导语言，不影响 IDE 界面语言） |
| 大小 | 93,966,336 字节（约 90 MB） |
| SHA-256 | `190d352c526821816a1a4107b93deb200620b52b38a79a4e05ad82ac628bf457` |
| 官方来源 | https://github.com/l0ng-ai/openidea/releases/tag/v0.1.59 |

## 使用

1. 双击 MSI 安装 OpenIDEA 0.1.59。
2. 启动 OpenIDEA，把本仓库的 `plugin/` 目录链接进去（见根目录 `README.md`
   的“让 OpenIDEA 使用它”）。
3. 首次在 `设置 › 插件` 里授权 Stocker 的 5 项权限。

## 说明

- 该安装包是 OpenIDEA 官方发布产物的副本，版权与许可归 OpenIDEA 项目所有，
  许可证与源码见官方仓库：https://github.com/l0ng-ai/openidea
- 文件小于 GitHub 单文件 100 MB 限制，可直接用普通 git 提交。
  如果后续托管到对单文件限制更严格的服务，可改用 Git LFS 或只保留官方下载链接。
- 安装包与插件源码相互独立：只想运行插件的话，安装 OpenIDEA 后链接
  `plugin/` 即可；只有需要从源码构建时才需要 `toolchain/` 里的 Rust 工具链。
