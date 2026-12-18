# 本机验收记录

## 0.3.0 多语言与打包 · 2026 年 12 月 18 日

- 使用 paru 2.2.1，在独立的 `PARU_CONF` 和空缓存中配置 [GitHub 来源](../packaging/paru/paru.conf)。`paru -Sy --pkgbuilds` 拉取仓库并审阅变更，`paru -Si buildlens` 显示 `buildlens-github` 和 `0.3.0-1`。核对配方后，`paru -S buildlens` 完成源文件校验、编译和安装。验收用临时权限助手将 pacman 安装目标限制在隔离目录，启用依赖检查。安装后确认有 136 个命令名，C 和 Verilog 样例分别显示 CC 和 RTL。未添加来源时不能据此推断 AUR 可用。
- [GitHub 正式版](https://github.com/nopcloudy/BuildLens/releases/tag/v0.3.0)的源码包与标签提交 `42f30e1` 的 `git archive` 归档一致。使用空的源码目录运行 `makepkg --verifysource`，校验通过后从公开下载的源码重新构建，19 项 Rust 测试全部通过。GitHub Actions 的 [Linux 和 Arch 构建](https://github.com/nopcloudy/BuildLens/actions/runs/50226023544)也均通过。
- 在空目录按中英文 README 的相同命令从 GitHub 下载 x86_64 包，核对 SHA-256 并通过 `paru -U` 安装。测试使用 fakeroot、临时根目录和主机现有 glibc、gcc-libs 的包记录，启用依赖检查。已验证包内程序、Fish vendor 脚本以及 C++、Java、Verilog 输出。此项仅验证本地包安装，AUR 按包名安装需要独立验收。
- `cargo test --locked` 单独验证解析、渲染和命令行行为。[118 行人工样例](../tests/fixtures/languages.simulated.txt)覆盖编译回显、构建进度和诊断。另有运行与交互命令的原样重放测试。样例用于检查识别规则，不能据此推断本机已安装全部工具。
- `python3 tests/languages.py` 的 23 项真实对照全部通过。实际调用 javac、Go、gfortran、tsc、Python、Ruby、Node.js、luac、protoc、glslangValidator、glslc、Bison、Flex、pdfLaTeX、npm 与 Meson。检查成功和失败的退出码、预期动作、输出文件是否生成，并逐字节对比三个程序运行场景的标准输出和错误流。
- `python3 tests/acceptance.py` 的 41 项既有验收全部通过，涵盖 GCC、G++、Clang、Make、Verilator、Icarus、CMake、Ninja、Cargo、rustc、Fish、信号、长行和配置恢复。以上两组外部测试在本机均无跳过。另一个环境若缺少编译器，测试会单列缺失项。
- `buildlens --list-tools` 的 136 个候选命令名包括交叉工具名、别名和按调用方式原样转发的命令。使用 `buildlens doctor` 查看本机的命令位置。测试过的版本与其他平台或版本之间仍可能有诊断格式差异。

## 0.2.0 详细模式 · 2026 年 12 月 18 日

- `cargo fmt --check`、严格 Clippy、15 个 Rust 测试和 Release 构建通过。真实编译及终端套件 41 组通过、0 跳过，新增详细模式对静默和回显启动的交互检查。
- 在 ysyx 的 `digital_lab/alu` 和 NVBoard 隔离副本中，分别从空构建目录运行 `make -j4` 与 `buildlens --verbose make -j4`。两份 `build/top` 和两份 `nvboard.a` 各自逐字节相同。
- 对 116 列 PTY 的真实日志去除 ANSI 着色并拼接续行，再用 Python shlex 独立分词。核对了 10 条回显命令、267 个参数。允许并行任务的命令先后变化，每条命令内部的参数顺序、值及重复次数一致。另核对了头文件路径、宏、警告开关、链接库和输出目标的颜色码。
- 已安装版本在真实用户 Fish 配置中运行临时 C++ 项目的 `buildlens --verbose make run`，键盘输入、无换行提示符和程序自己输出的伪编译行原样通过。复制测试配方的多行 G++ 正文回 Fish 再次编译，目标文件字节一致。README 的 `--filter` 预览命令验证通过。

## 0.1.0 初次交付

2026 年 12 月 17 至 18 日，CachyOS Linux x86_64，BuildLens 0.1.0。主机可见 Kitty 和 Code OSS 进程，代理会话的 TERM 曾报告 linux 或 dumb，无法只据此确认用户每个窗口的终端类型。测试使用可控前台 PTY，另行启动加载真实用户配置的交互 Fish。未修改原项目的 Makefile、源代码或清理其 build 目录。

## 结论与复现入口

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --check` | 通过 |
| `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test` | 7 个单元测试、4 个 CLI 测试通过 |
| `cargo build --release` | 通过，安装二进制 2,641,768 字节 |
| `fish -n integrations/fish/buildlens.fish` | 通过 |
| [真实编译及终端套件](../tests/acceptance.py) | 41 组通过，0 组跳过 |
| [FSM 与 NVBoard 对照](../tests/verify_fsm.py) | 同路径同参数，归档、ELF 逐字节相同，无窗口运行中断一致 |
| 实际用户安装 | 安装文件与项目产物一致，新交互 Fish 自动包装，原命令绕过有效 |

主要版本为 Fish 4.9.3、GNU Make 4.4.1、GCC/G++ 16.2.1、Clang 23.1.5、Verilator 5.054、CMake 4.5.1、Ninja 1.13.2、Rust 1.100.0。Icarus Verilog 和 VVP 13.0 来自本机 pacman 仓库记录指向的二进制包，仅在临时目录解包，并比对本机包数据库中的 SHA-256。只对测试命令添加 PATH。系统仍未安装这两个命令，新 Fish 会在安装工具后加载对应包装。

## 对照一 · 真实用户配置下的交互 Fish

使用临时 C++ 项目，真实 G++、Make 和 `fish -i -c`。可执行程序由测试编写，模拟逐行读取指令的终端交互，未运行 NEMU 本体。对照命令 `command make run` 和 `make run` 均返回 0，产物 SHA-256 相同。以下原样摘录，测试设置 NO_COLOR。

```text
g++ -O2 -Wall -Wextra -std=c++17 -Iinclude -MMD -c main.cpp -o main.o
g++ main.o -pthread -o top
nemu> step
RUN step
ERROR from application
```

```text
  CXX       main.cpp
  LINK      top
  RUN       top  (first output +0.505s)
nemu> step
RUN step
ERROR from application
  SUCCESS   command
  TIME      0.507s total
```

`nemu>` 没有换行，测试收到它后才输入 `step`。用户程序打印的 RUN 和 ERROR 没有变成新的阶段或错误计数。另用 `gcc -c bad.c` 验证编译错误仍返回 1，错误位置 `bad.c:1:25`、源代码、插入符和 note 均保留。`type make` 的函数来自用户 conf.d，`command -s make` 仍返回 `/usr/bin/make`。

安装后的补充检查中，含缺失表达式的 C 源文件在原始和自动包装两种调用下均返回 1。原始错误行、源代码和插入符逐行匹配，位置为 `syntax.c:1:30`。临时 Makefile 的 `make clean` 输出 CLEAN，成功移除仅供本次测试的目录。安装清单中的三个 SHA-256 均已校验，原始日志开关为关闭。

## 对照二 · 真实 ysyx FSM 与 NVBoard

两次均运行 `make -j4`，在同一个临时目录中先后从空构建目录开始。使用相同的前台终端、工具链和 NVBOARD_HOME，检查 Verilator 生成的链接规则确实指向副本。统计将 CRLF 统一为 LF，未算外部计时工具的附加输出。

| 项目 | 原始 | BuildLens |
| --- | ---: | ---: |
| 退出码 | 0 | 0 |
| 输出字节 | 6004 | 1284 |
| 外部墙钟秒数 | 26.477 | 24.566 |
| `make run` 观察进程后 Ctrl+C | SIGINT | SIGINT |

本轮输出减少约 78.6%。单次构建先后执行，受文件缓存与系统负载影响，不能据此断言编译速度提升。两份文件逐字节相同。本次同路径对照的 SHA-256 如下，换到另一临时路径时嵌入的路径可能导致哈希变化。

```text
nvboard.a  87570291f5860548db2e2cab3793f08ccab044c43d9ef7236f726618370be247
build/top  5fd959575b0b538c3029ba4ce1458dc6b51adf64c859b72dc0fa48fb6e1b0eb2
```

运行测试用 SDL dummy 和软件渲染，在各自的测试进程树中确认真实 `build/top` 持续运行至少 0.8 秒，再通过控制终端发送 Ctrl+C。两次父进程观察到的终止信号均为 2。启动命令被 Make 的 `@` 隐藏，程序没有输出，因此 BuildLens 未生成 RUN 或单独的构建完成时间。未实测窗口渲染、鼠标键盘操作和实际硬件外设。

早期一轮由 `script` 拉起 Fish，用户配置重设 NVBOARD_HOME，链接了原项目已有静态库。检查生成文件发现路径不一致，已丢弃该轮对照。原静态库时间戳未变。最终脚本直接通过 PTY 执行命令并校验库路径。另一次尝试 `make -B` 会在子 Make 中生成空归档，最终实验未使用该选项。

## 开销

独立进程以 `--format` 强制走双管道，2 组预热后交替先后次序，记录 12 组中位数，单位毫秒。差值用未舍入数字计算。测量包含进程启动和调度，不含 GUI。

| 任务 | 原始 | 包装 | 中位数差 |
| --- | ---: | ---: | ---: |
| `make good` 空任务 | 4.177 | 5.910 | +1.734 |
| `gcc -O2 -c hello.c -o bench.o` | 26.947 | 29.755 | +2.807 |

## 需求覆盖与限制

| 需求编号 | 验证方法 |
| --- | --- |
| 1–3 | GCC 单文件、G++ 多文件、普通 Make，比较目标文件或可执行文件字节 |
| 4–5 | 递归 Make 分别使用 pipe 与 FIFO jobserver。`make -j16` 实际观察到 8 条编译事件，无虚构总数 |
| 6–9 | 警告、编译错误、链接错误与 Makefile 语法错误，检查状态和原始诊断行。临时链接对象名按模式归一 |
| 10–13 | Verilator 生成 C++、WIDTH 系列和未定义信号。真实 Icarus 编译、错误诊断与 VVP 输出 |
| 14–16 | 中文加空格路径、引号、响应文件和强制 ANSI 诊断 |
| 17–20 | 前台 Ctrl+C、非 UTF-8、重定向、双流各 2 MiB、交互子进程及 GDB 批处理直通 |
| 21–22 | 6,000 个参数编译成功。12,000 个参数触发本机 GCC 启动 cc1 失败，两边均返回 2。另测超长原始行、续行和 C++ 模板上下文 |
| 23–25 | 退出 37 的隔离测试程序、已有简洁格式、程序自身的 ERROR、RUN 和伪编译行 |

另外实测 Clang、Clang++、RISC-V GCC、GNU ld/ar/objcopy/objdump、CMake、Ninja、Cargo、rustc。未安装 Yosys、SBT、Mill，Chisel/FIRRTL 等相关格式只验证了[明确标记的模拟日志](../tests/fixtures/secondary.simulated.txt)。缓存前缀用分词测试覆盖。第三优先级工具保留扩展入口，没有商业 EDA 实机验证。完整复现命令见 [维护文档](maintenance.md)。
