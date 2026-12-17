# 维护与扩展

## 处理链

```text
交互 Fish → CLI / 配置 → 透明 exec 或原参数 spawn
                                ├─ 真实终端 stdin，保留前台进程组
                                ├─ stdout ─┐
                                └─ stderr ─┴─ poll → 每流独立组行 → 解析 → Event → 渲染至原流
                                              └─ 可选原始日志
```

- `src/cli.rs` 只解析工具名之前的选项。`src/config.rs` 负责 TOML、字段校验及规则编译。`src/manage.rs` 管安装清单、指纹检查、备份、诊断和卸载。
- `src/runner/terminal.rs` 确认三个描述符均指向相同的前台终端。新建两个只用于接收输出的 PTY，关闭从端输出后处理，换行转换由真实终端完成。不会创建新会话或抢占控制终端。无法安全创建通道时在启动子程序前回退到 exec。
- `src/runner/mod.rs` 同时读取两路输出，使用 Linux pidfd 感知退出，旧内核退回有限时轮询。子程序退出后只排空就绪数据，防止有后台进程持有输出端而无限阻塞。用户强制格式化非终端时改用独立管道。
- `src/runner/signal.rs` 对终端已经广播的中断避免二次发送。显式发给包装器的终止信号转给直接子进程，窗口调整同步到输出 PTY。主程序用原信号重新终止自身，让父进程能区分退出和信号。外部进程管理器需终止整组任务时应按进程组发送信号。
- `src/runner/stream.rs` 每路单独保留未完成行，约 25 毫秒后透传未换行提示，遇到超过 1 MiB 的记录就原样输出到行尾。反斜杠续行只在缓冲区内合并。无效 UTF-8、含 NUL、无法识别的行会回到原始字节。解析异常在记录边界捕获，已启动的编译命令绝不重跑。
- `src/parser/` 先识别诊断，再识别进度、工具原生简洁消息和命令。`command.rs` 只拆分参数，不对日志做 Shell 展开。直接调用的响应文件仅用于展示副本，不改传给子进程的 argv。`src/event.rs` 存放统一事件，`src/formatter/` 管路径、主题、标签和摘要。
- `integrations/fish/buildlens.fish` 保留同名补全和既有函数。子进程带 `BUILDLENS_ACTIVE=1` 防止嵌套包装。Make 的 jobserver 描述符和 MAKEFLAGS 原样继承。交互命令有很强的终端耦合时，应在 `passthrough` 中增加明确的绕行条件。

## 详细模式的两个表示

`src/formatter/verbose.rs` 以解码后的参数判断类别，以原始切片绘制命令。两者个数不能对齐、出现不支持的续行或命令无法确认时，保留原文。`unicode-width` 按终端列估算显示宽度，ANSI 转义不占列。对于长于一行的单个参数，优先保留可复制性，交给终端自然折行。记录每层 Make 的进入与离开次数，同层并发任务不会因一个子任务先结束而提前减小缩进。无进程标识的并行日志只能近似表示当前层次。

改动后运行 `cargo test --test verbose`。测试会比较原始命令与展示正文解析出的参数序列，同时检查宏定义原始引号、成对选项、中文列宽、同层并发、未知文本和非 UTF-8 字节。所有排版都发生在输出端。

## 调研与取舍

[Colormake](https://github.com/pagekite/Colormake) 是 Make 外层包装加颜色过滤器，适合借鉴透明调用形式。[pmake 示例](https://gist.github.com/randomeval/ff088b9b0052f68b5a38419de44ed8a0) 提供实时缩短构建日志的思路，直接跳过了 run 类目标。两者没有作为运行时依赖。BuildLens 复用 [shell-words](https://docs.rs/shell-words/latest/shell_words/fn.split.html) 的引号处理，以及 [vte](https://github.com/alacritty/vte) 驱动的 [strip-ansi-escapes](https://docs.rs/strip-ansi-escapes/) 解析副本。进程管理参考 [Linux PTY 手册](https://man7.org/linux/man-pages/man7/pty.7.html)、[GNU Make 手册的 jobserver 章节](https://www.gnu.org/s/make/manual/make.pdf#page=166)、[Fish 的 status 命令](https://fishshell.com/docs/current/cmds/status.html) 和 [补全说明](https://fishshell.com/docs/current/interactive.html)。

## 添加工具

1. 只有项目自定义的简洁日志时优先用 `[[rules]]`。商业工具如 Vivado、VCS、Verdi、QuestaSim、ModelSim、Xcelium、OpenROAD、Design Compiler、HSPICE 可先经 Make 输出或 `--filter` 验证。默认不自动拦截这些独立命令。
2. 新工具涉及真实语法时，在 `src/parser/` 增加解析器，返回现有 `Event` 类型。不能确定时返回 `Raw`。给有效命令、相似普通文本、诊断多行、无效输入各加一个测试。模拟日志用 `.simulated.txt` 命名。
3. 在 `src/parser/toolchains.rs` 定义命令与子命令识别逻辑。需要加入自动包装时将命令名按行加入 `integrations/tools.txt`，由 `--list-tools`、Fish 和 `doctor` 共享。直接执行和日志回显复用同一组规则。交互、运行、查询、机器输出等调用返回 `Some(Event::Raw)`。仅在沿用旧解析路径时返回 `None`。
4. 新主题只接触 `formatter/theme.rs` 和配置校验。新颜色需在 NO_COLOR、深浅背景以及小尺寸下检查。不要依赖特定字体。

## 复现

在仓库根目录依次运行。Python 只用于测试脚本，Rust 测试组件由 Cargo 管理。使用 Python 3 标准库的验收脚本会创建临时项目与临时 HOME，绝不对实际用户安装执行卸载测试。

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
fish -n integrations/fish/buildlens.fish
python3 tests/languages.py
python3 tests/acceptance.py
python3 tests/verify_fsm.py ~/Projects/ysyx/ysyx-workbench --run-headless
```

最后一条是按需运行的本机集成实验，需要可信的对应目录布局、Make、G++、Python、Verilator 与 SDL2 等 NVBoard 开发依赖。脚本只复制必要的项目目录和文件，拒绝链接输入，显式设置临时 NVBOARD_HOME，并分别执行原始与包装的 `make -j4`。两次复用相同源码路径，各自从空构建目录开始。它会检查生成规则中的库路径，比较归档、ELF 的 SHA-256 和实际字节。可选 `--run-headless` 使用 SDL dummy 建立无窗口运行环境，观察进程后向独立控制终端发送 Ctrl+C。复制目录无法约束任意 Makefile 中硬编码的外部副作用，运行变更过的项目之前请先检查构建规则。

## 排障顺序

先执行 `type make`、`command -s make` 和 `buildlens doctor`。已有缩写和其他插件可以先于包装函数生效。确认处于前台交互式终端，检查 CI、MAKELEVEL、BUILDLENS_ACTIVE、工具开关和 TOML 错误。对照 `command make …` 与 `buildlens --verbose make …`，再使用同一份脱敏日志离线回归。比较产物前应先比对生成规则的库路径、环境和输入。此项目的 `-B` 会传入子 Make，可能强制重建不该重建的库，不能用它代替相同的空构建目录。
