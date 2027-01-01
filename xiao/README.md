# OpenCode-Xiao 发布手册

当前发行目标：Apple Silicon，macOS。个人使用版采用 ad-hoc 签名，没有 Apple 公证。只从本仓库的 [Releases](https://github.com/tcts8676-byte/xiaoxiong-open-code/releases) 下载。请保留系统安全检查。下载后放到可写的 `~/Applications/OpenCode-Xiao.app`，不要在只读磁盘映像上运行更新。

## 看一次发布

打开 [Actions → OpenCode-Xiao Release](https://github.com/tcts8676-byte/xiaoxiong-open-code/actions/workflows/release.yml)，点一次运行记录，依次展开：

1. **plan**（Ubuntu）：`plan.py` 每小时第 17、47 分检查官方稳定 Release，GitHub 调度可能延迟。只选有 Apple Silicon 桌面 ZIP 的版本，每次处理一个版本。没有新版时，其余两个任务显示跳过，属于正常情况。`sync.sh` 只取官方标签的 `packages/desktop`，以 `upstream` 为共同祖先合到 `main`，先推到 `build/运行编号-尝试次数`。
2. **mac**：从官方对应版本的 ZIP 校验并提取 CLI，按 `rust-toolchain.toml` 和 `Cargo.lock` 编译，运行离屏预览检查头像，再打包 ZIP 和 DMG。此任务只读仓库，拿不到签名私钥。
3. **publish**：在干净的 Ubuntu 任务中计算摘要，用仓库 Secret `XIAO_RELEASE_KEY` 签署 `latest.json`，用公钥复核。若主分支有新提交则停止，避免覆盖别人的改动。成功后更新 `main`、`upstream` 和版本标签，发布带签名的 Release。仅手工创建一个同名标签不会产生更新包。

## 自己改了功能，想单独发一版

先将定制修改提交并推送到 `main`。在上面的 Actions 页面点 **Run workflow**，选 `main`，勾选 **Publish another Xiao build**，再运行。例：`v2.6.7` → `v2.6.7-xiao.2`。不要手改 `xiao/version`。不勾选时，只检查官方新版本。已有同版本构建时，客户端按数字比较构建号，拒绝降级。

## 客户端更新

自动检查跟随设置里的开关，启动约 20 秒后首次检查，之后每小时一次。也可以从应用菜单或设置选择检查更新。客户端只信任内置 `public.pem` 验证通过的清单。选择下载后，等待校验完成的提示，保存工作，再用 ⌘Q 正常退出。助手在退出后替换应用并重新启动，启动失败尝试恢复旧包。检测进程存活只能发现部分启动失败。升级程序不修改会话或服务端配置。

## 红色失败记录

- **plan** 冲突：查看 `sync/v版本` 的 PR 和冲突清单，手工解决后保留合并历史，核对 `xiao/version` 和 `upstream` 指针后重新运行。禁止用强推覆盖主分支。
- **mac** 失败：先查看首个编译或校验错误，修复后重新运行。失败的 `build/` 分支可用于排查。
- **publish** 失败：检查密钥、公钥及标签是否匹配。若标签已推送、Release 未完成，先核对指向的提交和草稿，再重试发布任务。不要覆盖已发布的包，用更高构建号修复。
- 公共仓库连续 60 天没有活动时，GitHub 可能禁用计划任务，可在 Actions 页面重新启用。保护仓库写入权限，尤其是工作流文件；私钥不得提交到 Git 或写进日志。
