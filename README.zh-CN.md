# BuildLens

[English](README.md) · [工具清单](integrations/tools.txt) · [验收记录](docs/validation.md) · [发布手册](docs/publishing.md)

BuildLens 给交互式 Fish 中的构建命令整理输出。Rust 实现，面向 Linux。安装后照常运行 `make`、`make -j16`、`make run`、`gcc`、`verilator` 或 `cmake --build build`。项目无需改动 Makefile。运行时无需 Python、Node.js 或常驻服务。

## 0.3.0 的语言与工具

`buildlens --list-tools` 列出 136 个候选命令名，含别名、交叉编译器和需要直通的入口。`buildlens doctor` 显示本机可用的命令。Fish 只为已安装且没有同名冲突的命令生成函数。不同工具的支持深度见[实测与样例的区分](docs/validation.md)。

| 工具类型 | 示例 |
| --- | --- |
| 系统与本地开发 | GCC、Clang、LLVM、ARM、RISC-V、Rust、Go、Zig、Swift、Fortran、D、Ada、Pascal、Nim |
| 数字电路与 GPU | Verilator、Icarus、Yosys、GHDL、NVC、CUDA、HIP、GLSL、HLSL |
| JVM、.NET 和函数式语言 | Java、Kotlin、Scala、Groovy、C#、F#、OCaml、Haskell、Erlang、Elixir |
| Web 和脚本 | TypeScript、Vue、Svelte、Vite、esbuild、Python 字节码、Ruby、Node.js、PHP 语法检查、Lua |
| 构建与代码生成 | Make、CMake、Ninja、Cargo、Meson、Bazel、Gradle、Maven、Protobuf、Bison、Flex、非交互 TeX |

例如，`go build`、`tsc --noEmit`、`python3 -m py_compile` 与 `npm run build` 可以整理输出。`go run`、`python3 app.py`、`node app.js` 和 `npm run dev` 默认原样执行。常规运行、调试和机器可读输出建议直接用 `--raw` 保证字节一致。

## 快速开始

### 通过 paru 按包名安装（Arch Linux / CachyOS x86_64）

**当前软件源为 GitHub，AUR 尚未上架。** 要使用 `paru -S buildlens`，只需在 `~/.config/paru/paru.conf` 末尾添加下面这一段。如果设置过 `PARU_CONF` 或 `XDG_CONFIG_HOME`，请修改实际生效的用户配置。新建配置时，建议在文件开头加上 `Include = /etc/paru.conf` 保留系统设置。已有配置请勿覆盖。可参考[完整配置示例](packaging/paru/paru.conf)。

```ini
[buildlens-github]
Url = https://github.com/nopcloudy/BuildLens.git
Path = packaging/paru/buildlens
```

```sh
paru -Sy --pkgbuilds
paru -S buildlens
```

第一条命令刷新 PKGBUILD 仓库，出现变更时请先审阅。第二条用[打包配方](packaging/paru/buildlens/PKGBUILD)从 GitHub 正式版源码构建并安装。可用 `paru -Si buildlens` 查看来源和版本。自定义来源优先于 AUR 的同名包，删除 `[buildlens-github]` 配置段即可停用。无需修改 `pacman.conf`。

### 下载预编译包安装（Arch Linux / CachyOS x86_64）

从 [v0.3.0 发布页](https://github.com/nopcloudy/BuildLens/releases/tag/v0.3.0) 下载 [Arch 安装包](https://github.com/nopcloudy/BuildLens/releases/download/v0.3.0/buildlens-0.3.0-1-x86_64.pkg.tar.zst)，也可以直接在空目录执行下面的命令。下载成功且 SHA-256 校验通过后，才会调用 `paru` 安装。随后打开新的 Fish。

```sh
curl -fLO --retry 3 --retry-all-errors https://github.com/nopcloudy/BuildLens/releases/download/v0.3.0/buildlens-0.3.0-1-x86_64.pkg.tar.zst &&
echo 'e41f9418443c81027cb7516dc8248c4a694f02632020d3d472d86ef12b16f974  buildlens-0.3.0-1-x86_64.pkg.tar.zst' | sha256sum -c - &&
paru -U ./buildlens-0.3.0-1-x86_64.pkg.tar.zst
```

系统包通过 `paru -R buildlens` 卸载。要自行打包，在安装了 base-devel、Git 和 Rust 的 Arch 上使用干净的 Git 检出，执行 `bash packaging/arch/release.sh`。构建结果与 AUR 配方在 `dist/`。发布时必须使用与标签提交一致的源码包，详见[发布手册](docs/publishing.md)。

### 用户级源码安装

请选择一种安装方式。若用户目录和系统中各有一个版本，先用 `type -a buildlens` 确认当前调用的是哪个版本。

在项目根目录执行以下命令。安装需要 Rust 1.91 或更高版本及 Cargo。Fish 自动集成只在交互会话中加载。

```fish
./install.sh
source ~/.config/fish/conf.d/buildlens.fish
buildlens doctor
type make
```

也可以打开新的 Fish 代替 `source`。首次安装无法直接更改已经运行的父 Shell。`type make` 应指向 BuildLens 的函数，`command -s make` 仍指向系统程序。已有函数或缩写优先，若你的 grc 或自定义函数占用了命令名，可以使用显式调用。不会替换系统程序或修改原有 `config.fish`。

| 使用场景 | 命令 |
| --- | --- |
| 按原习惯构建 | `make -j16`、`make run`、`make clean` |
| 仅这一次绕过 | `command make run` 或 `buildlens --raw make run` |
| 关闭或恢复自动包装 | `buildlens disable` 或 `buildlens enable` |
| 查看开关、配置、环境 | `buildlens status`、`buildlens config`、`buildlens doctor` |
| 单次显式使用 | `buildlens make run` 或 `buildlens gcc -c main.c` |
| 完整命令分色、分组和缩进 | `buildlens --verbose make run` |
| 隐藏构建动作和成功摘要 | `buildlens --quiet make` |
| 再隐藏警告标题与摘要 | `buildlens --errors-only make` |
| 不缩写输入路径 | `buildlens --full-paths make` |
| 重放已有日志，不执行命令 | `buildlens --filter < build.log` |
| 明确要求在重定向时也格式化 | `buildlens --format make > stages.log 2> diagnostics.log` |
| 卸载用户级安装 | `buildlens uninstall` 或 `./uninstall.sh` |

BuildLens 的选项放在工具名之前，工具名之后的参数完整传递。`disable` 和 `enable` 改的是配置开关，已加载集成的每个 Fish 从下一条命令起生效，显式使用独立于此开关。成功、失败和时间摘要写入 stderr。安静模式仍保留未知文本、源代码上下文及补充说明，以免误删错误或程序输出。

## 详细模式

从 0.2.0 起，`buildlens --verbose make run` 先显示动作与目标，再缩进显示完整命令。`make[1]` 等目录消息增加一层缩进，离开后恢复。Verilator 自带的报告保留原始数据。普通 `make run` 仍使用简洁模式，`buildlens --raw make run` 保留完全原始的输出。

例如，下列编译行在详细模式中按相邻类别换行。复制时从 `g++` 开始选到最后一行，不要选上面的 CXX 标题。复制外部日志中的命令之前请先确认其内容可信。

```text
  CXX       csrc/main.cpp
      g++ -O3 -std=c++17 \
          -Iinclude \
          -DTOP_NAME="\"Vtop\"" \
          -Wall -Wextra \
          -c csrc/main.cpp \
          -o build/main.o
```

同类参数分散在不同位置时会分别显示，原顺序和重复参数都保留。反斜杠续行只加在完整参数之间，`-o 文件`、`-CFLAGS 参数`、`-LDFLAGS 参数` 等成对显示。长路径不会从中间截断。详细命令保留完整路径，标题仍可按显示配置缩写。直接调用编译器时，Shell 已移除外层引号，BuildLens 依据实际参数重新引用。Make 回显里的引号和转义按原文保留。

用下面这条命令预览配色。`--filter` 只读标准输入，不执行示例命令。

```fish
printf '%s\n' 'g++ -O3 -std=c++17 -Iinclude -DTOP_NAME="\"Vtop\"" -Wall -Wextra -c csrc/main.cpp -o build/main.o' | buildlens --verbose --filter
```

## 一次真实的 FSM 构建

以下摘自 `ysyx-workbench/digital_lab/fsm` 与 NVBoard 的隔离副本，临时目录统一写作 `<tmp>`。省略号标出为阅读而省去的参数和行。完整实测范围见 [验收记录](docs/validation.md)。

```text
python3 <tmp>/nvboard/scripts/auto_pin_bind.py constr/top.nxdc <tmp>/fsm/build/auto_bind.cpp
+ CXX -> NVBOARD_HOME/src/vga.cpp
…
verilator -MMD --build -cc -O3 --x-assign fast --x-initial fast --noassert …
g++ -I. -MMD -I/usr/share/verilator/include … -c -o main.o <tmp>/fsm/csrc/main.cpp
g++ auto_bind.o main.o verilated.o verilated_threads.o Vtop__ALL.a … -o <tmp>/fsm/build/top
```

同一项目经 BuildLens 显示的部分行如下。四个 RTL 文件来自同一次 Verilator 调用。

```text
  GEN       build/auto_bind.cpp
  CXX       NVBOARD_HOME/src/vga.cpp
…
  AR        build/nvboard.a
  RTL       vsrc/top.v  vsrc/ps2_keyboard.v  vsrc/keyboard_ctrl.v  vsrc/hex_decoder.v
  CXX       build/auto_bind.cpp
  CXX       csrc/main.cpp
  CXX       /usr/share/verilator/include/verilated.cpp
  CXX       /usr/share/verilator/include/verilated_threads.cpp
  GEN       Vtop__ALL.cpp
  CXX       Vtop__ALL.cpp
  LINK      build/top
```

## 如何解读输出

- `CC`、`CXX`、`CPP`、`AS`、`AR`、`LD`、`LINK`、`RTL`、`LINT` 等表示观察到的命令或工具输出。命令回显只证明有这个动作，无法证明已经成功。编译器单步编译并链接时只显示最终链接目标。
- Ninja 和 CMake 有真实分子、分母或百分比时保留该值。GNU Make 的 `-j16` 指并行上限，无法据此推导总任务数。BuildLens 不补造进度。
- 诊断保留原始文件名、位置、错误码、正文、上下文和插入符。只给识别出的标题加标签，ANSI 标题会先提取纯文本。统计单位为识别出的诊断标题行，相关工具对同一错误追加的失败消息可能有多行。
- 路径按启动目录相对化，其他 HOME 内路径使用 `~`。始终保留相对子目录，避免并行任务后续出现同名文件时产生歧义。诊断位置保持原样，便于 Code OSS 跳转。`--full-paths` 保留命令本来的路径形式。
- 支持引号、反斜杠续行、常见缓存前缀和 RISC-V 交叉工具链。直接调用编译器时可读取当前目录树内的普通 `.rsp`、`.args`、`.response` 文件，总计最多 256 KiB，拒绝嵌套引用。Make 回显与离线日志中的响应文件从不打开。阶段不明确时保留原行。
- `RUN … (first output +…s)` 表示从启动构建命令到首次观察到运行输出的时间，包含启动开销。`TIME … total` 是整条命令的墙钟耗时，含等待输入和仿真时间。静默启动、极短进程、子 Shell 或多进程并发时可能无法确认切换，此时不补造构建结束时刻。

## 交互和透明性

Fish 只在标准输入、输出和错误都是终端，且未处于命令替换、CI、子 Make 或嵌套包装时自动介入。命令补全仍按原命令名加载。脚本、管道、重定向和非前台终端默认原样执行。显式 `--format` 是给批量日志处理的选项，会在非终端使用两条管道，子程序可能改变缓冲策略。需要原始数据或交互时避免强制此模式。

交互构建沿用原 stdin、控制终端和前台进程组。stdout 和 stderr 分别经输出 PTY 交给同一个事件循环。无换行提示会在短暂等待后原样转发。不会注入 `-s`、`-j` 或其他构建参数，也不接管 Make jobserver。退出码和终止信号向调用方传递。

已知的 `gdb`、`debug`、`menuconfig` 等目标、直接运行 `vvp`、工具帮助、部分机器可读模式等走透明执行。普通 `make run` 尝试识别可执行文件回显，或从 Linux `/proc` 观察唯一存活的项目内子程序。切换后按原始字节转发。任意 Makefile 没有标准的构建与运行分界。静默的瞬时程序若打印出完全像构建命令的文本，仍可能被误识别。两路输出的跨流顺序也无法严格恢复。要求三个文件描述符指向同一终端设备、直接对 stdout 修改终端模式、运行全屏 UI 或后台守护进程时，请用 `command make …`。

## 配置与卸载

默认位置如下，支持绝对路径形式的 `XDG_CONFIG_HOME` 和 `XDG_STATE_HOME`。

| 位置 | 用途 |
| --- | --- |
| `~/.local/bin/buildlens` | 独立可执行文件 |
| `~/.config/fish/conf.d/buildlens.fish` | 交互函数 |
| `~/.config/buildlens/config.toml` | 用户配置 |
| `~/.config/buildlens/install.sha256` | 安装文件指纹 |
| `~/.local/state/buildlens/logs/` | 可选原始输出日志，默认关闭 |

配置缺失时使用默认值，语法或字段错误时提示并直通原始命令。详见 [配置说明](docs/configuration.md) 和 [示例 TOML](config.example.toml)。升级可重新执行 `./install.sh`。安装器检查已有文件，拒绝覆盖来源不明或被本地修改的二进制和集成脚本。更新已管理文件前将旧内容保存为相邻的 `.bak.<时间戳>`。恢复配置时先核对备份，保留当前版本后将需要的备份复制回原路径。

卸载只移除指纹匹配的安装文件和未改动的默认配置。用户配置、已有文件、备份、日志和项目源码保留。已打开的 Fish 在二进制消失后会转发到原命令，新会话不再加载包装。若卸载提示本地改动，请先另存自定义内容，核对并恢复对应安装版本后再卸载。

[维护与测试](docs/maintenance.md) 包含架构、上游项目调研、扩展规则和可复现实验。
