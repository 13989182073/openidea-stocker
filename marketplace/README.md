# 上架 OpenIDEA 社区插件市场

提交入口是社区登记仓库：

**https://github.com/l0ng-ai/openidea-plugins**

`https://github.com/l0ng-ai/openidea/releases/latest/download/plugins-index.json`
是聚合后的市场索引，不能直接提交；登记仓库合并后，OpenIDEA 的 workflow 会在一小时内
把它并入这个 `plugins-index.json`。

本目录里的两个 TOML 是提交模板，复制到登记仓库的对应路径即可。

## 上架状态

| 版本 | 状态 | 包 SHA-256 |
|---|---|---|
| 1.3.1 | 已上架（PR [#601](https://github.com/l0ng-ai/openidea-plugins/pull/601)，维护者 l0ng-ai 合并于 2026-12-10 04:10 UTC） | `bce950b06ca5bf6170a4b03d87d8f89f3cc7f45833a1af7b51cb243319ba16ee` |
| 1.3.2 | 登记 PR [#605](https://github.com/l0ng-ai/openidea-plugins/pull/605) 已由维护者合并于 2026-12-10 06:10 UTC（修复侧栏图标不可见） | `de744ed145a4d4a48f7c23a273f5a3c8d29e0ecc9145ad7d5236c4d38a952d17` |
| 1.3.3 | 已发版，登记 PR [#608](https://github.com/l0ng-ai/openidea-plugins/pull/608) 待维护者合并（简介改版、中英文概览、反馈渠道） | `17ab7a7a0d4d6029af8c7fe3f38ab04bdd9e634c5e3467b4dda327aad6549835` |
| 1.3.4 | 已上架（市场搜索关键词优化） | `ea4b7ebb08d3ef4ec7c9c0825e42d75fe025e3632c9b797401a6d741a1fd851a` |
| 1.4.0 | 评审发现 2 个 P2（刷新按钮置灰、空行情响应），未登记 | `20e32e99f2786d5a5bc0cecdfae31c4bf44af9762cd69ad5a60c023e5675cc42` |
| 1.4.1 | 已发版，PR [#638](https://github.com/l0ng-ai/openidea-plugins/pull/638) 已更新为 1.4.1，待复审（指数点位、设置即时生效、窄窗自适应；修复评审问题） | `0feb627508828675b32cb8f6b1546fba4d3f80910ae566c67afdf600bdc06c67` |

登记仓库合并后会重建它自己的 `index.json`，OpenIDEA 的 workflow 再于一小时内并入
`plugins-index.json`；IDE 每天读一次索引，也可以在 `设置 › 插件` 的齿轮菜单点
**重新扫描插件**。

后续发版只需要：改 `plugin.toml` 版本 → `bash ship.sh` → 打 tag 推送 → 向登记仓库提一个追加
`[[versions]]` 的 PR（见下文“提交到社区登记仓库”）。旧版本条目要保留，IDE 会给老版本
OpenIDEA 选它能加载的最新版本。

## 当前发布信息

| 项目 | 值 |
|---|---|
| 发布者 id | `luckone` |
| 插件 id | `luckone.stocker` |
| 版本 | `1.4.1` |
| 源码仓库 | https://github.com/13989182073/openidea-stocker |
| 发布者公钥 | `FaOwDApgJcbT5VJTvbi1K+z9SQAN1mSZNZacpigV+8A=` |
| 私钥文件 | `.secrets/luckone.key`（**只在本地，已 gitignore**） |

## 一次性准备

1. **备份私钥**。`.secrets/luckone.key` 是 44 字符的 base64 Ed25519 seed。
   拿到它的人就能以 `luckone` 身份发布插件。不要提交、不要发到聊天里。
   建议复制到密码管理器或离线介质。
2. **配置 GitHub Actions secret**。在 GitHub 仓库
   `13989182073/openidea-stocker` → Settings → Secrets and variables → Actions →
   New repository secret：
   - Name: `PUBLISHER_KEY`
   - Secret: `.secrets/luckone.key` 的完整内容（不要带换行）

## 发布一个版本（AI 可全程操作）

1. 更新 `plugin/plugin.toml` 的 `version` 和 `change-notes`，跑 `bash ship.sh` 提交推送。
2. 打 tag 并推到 GitHub（tag 必须与 `plugin.toml` 的 version 一致）：

   ```bash
   VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' plugin/plugin.toml | head -1)
   git tag "v$VERSION"
   git push github "v$VERSION"
   ```

3. GitHub Actions 的 `release` workflow 会自动：
   - 在 ubuntu 上跑单元测试、编译 `wasm32-wasip2`；
   - 下载官方 Linux 版 `openidea-plugin`；
   - 用 `PUBLISHER_KEY` 运行 `openidea-plugin pack --publisher luckone` 签名；
   - 创建 GitHub Release，上传 `.oiplugin` 和 `SHA256SUMS.txt`。
4. 等 Release 资产出现后下载并复核 SHA-256、包内 `plugin.toml` 的版本：

   ```bash
   BASE="https://github.com/13989182073/openidea-stocker/releases/download/v$VERSION"
   curl -fsSL -o "/tmp/luckone.stocker-$VERSION.oiplugin" "$BASE/luckone.stocker-$VERSION.oiplugin"
   curl -fsSL -o /tmp/SHA256SUMS.txt "$BASE/SHA256SUMS.txt"
   sha256sum "/tmp/luckone.stocker-$VERSION.oiplugin"
   unzip -p "/tmp/luckone.stocker-$VERSION.oiplugin" plugin.toml | head -8
   ```

5. 把新版本追加到本目录 `plugins/luckone.stocker.toml`（保留旧版本）和上方状态表，
   再跑一次 `bash ship.sh`。
6. 按下一节更新登记仓库并创建/更新 PR。

## 提交到社区登记仓库

本地 clone（如不存在）：

```bash
git clone https://github.com/13989182073/openidea-plugins.git
cd openidea-plugins
git remote add upstream https://github.com/l0ng-ai/openidea-plugins.git
```

1. `git fetch upstream`，从 `upstream/main` 建分支
   `add-luckone-stocker-$VERSION`。
2. 在 `plugins/luckone.stocker.toml` 追加 `[[versions]]`（URL 指向新 Release，
   `sha256` 用 `SHA256SUMS.txt` 的值），保留所有旧版本条目。
   `publishers/luckone.toml` 首次上架后无需再改。
3. 提交并推送到 fork：`git push origin add-luckone-stocker-$VERSION`。
4. 用 GitHub API 创建或更新 PR（token 从本机 git 凭据管理器读取，
   不要打印、写文件或提交）：

   ```bash
   token=$(printf 'protocol=https\nhost=github.com\n\n' | git credential fill | sed -n 's/^password=//p')
   curl -s -X POST -H "Authorization: Bearer $token" \
     -H "Accept: application/vnd.github+json" \
     https://api.github.com/repos/l0ng-ai/openidea-plugins/pulls \
     -d '{"title":"Add luckone.stocker '"$VERSION"'","head":"13989182073:add-luckone-stocker-'"$VERSION"'","base":"main","body":"..."}'
   ```

   已有 PR 用 `PATCH /pulls/<number>` 改标题/描述，用
   `POST /issues/<number>/comments` 回复评审。外部贡献者 token 请求
   `requested_reviewers` 会 404，在评论里请维护者复审即可。

5. 首次上架会由维护者审核源码、许可证和申请的权限：
   - `storage`：保存自选、持仓和设置；
   - `net:qt.gtimg.cn` / `net:smartbox.gtimg.cn`：腾讯行情与股票搜索；
   - `net:hq.sinajs.cn` / `net:suggest3.sinajs.cn`：新浪备用行情/搜索与加密货币。
6. CI 会下载包、校验 SHA-256、运行 `openidea-plugin check` 并用发布者公钥验签；
   合并后一小时内进入默认市场。

## 注意

- `owners` 必须是 **GitHub 账号**（当前 `13989182073`），不是发布者 id `luckone`。
- 包必须由公开源码构建；本仓库的 `plugin/dist/plugin.wasm` 来自 `rust/`。
- 不要提交 `.secrets/`、`publisher.key` 或任何私钥。
- 更换密钥时先用旧密钥背书新密钥，再更新 `keys`；丢失私钥只能申请吊销。
