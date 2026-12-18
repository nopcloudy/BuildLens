# GitHub 与 AUR 发布手册

在可信 Arch Linux 打包环境中从已提交的版本构建。脚本默认以 `nopcloudy/BuildLens` 为拟用上游，分叉时先设置 `BUILDLENS_GITHUB_OWNER`。检查 Cargo.toml 的版本号与 Git 标签。脚本不会向任何远端上传。

```sh
bash packaging/arch/release.sh
cd dist
sha256sum -c SHA256SUMS
paru -U --print ./buildlens-*.pkg.tar.zst
```

打包时使用 Git 已提交树的源码快照、固定 Cargo.lock 和源码 SHA-256。首次构建依赖可访问 crates.io 或已填充的 Cargo 缓存。Arch 包安装二进制、Fish vendor 配置、文档和许可证。它不写用户 HOME。若之前执行过项目的用户级安装，先核对 `command -s buildlens` 和 `buildlens status`，避免旧副本遮蔽系统包。迁移前请备份自定义设置，用户版用 `buildlens uninstall` 卸载，系统包用 `paru -R buildlens` 卸载。

## 公开发布

1. 核对发布账号、隐私邮箱、许可证、README 和 Git 标签。把仓库推送至确认过的 GitHub 远端，检查 CI。打包脚本不会创建远端。
2. 在同一标签下创建发布版本，上传脚本实际生成的 `buildlens-版本.tar.gz`、Arch 包和校验文件。可单独附上视频。不要用自动生成的 GitHub Source code 替代已计算哈希的源码包。
3. 从临时目录仅复制 `dist/aur/PKGBUILD` 与隐藏文件 `dist/aur/.SRCINFO`，执行 `makepkg --verifysource`、`makepkg --cleanbuild`。再检查对应包在官方源和 AUR 中是否重名，按 [Arch AUR 提交规范](https://wiki.archlinux.org/title/AUR_submission_guidelines) 检查许可证、维护者和打包内容。
4. 在已绑定 AUR 账号的独立 Git 仓库中，审核后仅提交 PKGBUILD 与 .SRCINFO 到 `ssh://aur@aur.archlinux.org/buildlens.git`。AUR 不接收二进制包。确认 AUR RPC 可查询且在干净环境用 `paru -S buildlens` 成功安装后，才把这条命令列为公开安装方式。

## 同步 GitHub 上的 paru 来源

发布新版本后，从干净目录下载并校验实际的 Release 源码包。将验证过的配方与 `.SRCINFO` 一起同步到 `packaging/paru/buildlens/`。每次更新都要检查 `makepkg --printsrcinfo` 和已提交文件一致，刷新 `paru -Sy --pkgbuilds` 并试装。不要用含发行后文档修改的主分支重新生成旧版本源码包。

验证 AUR 时应使用未配置自定义来源的环境，先执行 `paru -Si --aur buildlens`。自定义来源比 AUR 优先，普通查询成功只能说明当前配置有可用包。AUR 正式上线后应更新两个 README 并说明如何移除临时来源。
