# 配置参考

配置文件默认在 `~/.config/buildlens/config.toml`，用 `buildlens config` 查看路径和内容。文件保存在 `$XDG_CONFIG_HOME/buildlens` 时优先使用该位置。修改后下次调用生效，缺失字段使用默认值。未知字段会提示错误，构建命令随后原样执行。可用 `buildlens status` 只校验配置并查看开关。

## 通用与显示

| 键 | 默认值 | 行为 |
| --- | --- | --- |
| `general.enabled` | true | 交互 Fish 自动包装开关 |
| `general.theme` | minimal | 支持 minimal、kernel、cargo、monochrome、catppuccin、custom |
| `general.color` | auto | auto 按终端判断，always 强制，never 关闭。设置 NO_COLOR 会关闭新增的颜色 |
| `general.show_time` | true | 输出 TIME 总耗时和可识别的首次程序输出时刻 |
| `general.show_summary` | true | 显示命令状态与识别的诊断标题行计数 |
| `general.show_progress` | true | 在折叠操作中保留工具给出的进度 |
| `general.show_icons` | false | 使用普通 Unicode 符号，无需 Nerd Font |
| `general.preserve_unknown` | true | 安全约束，设为 false 会报错并直通 |
| `display.shorten_paths` | true | 只对动作路径做目录缩写，不改变诊断位置 |
| `display.collapse_flags` | true | 关闭后保留识别出的命令原文，关闭目录和内部命令隐藏可进一步减少过滤 |
| `display.hide_directory_messages` | true | 隐藏已识别的 Make 进入和离开目录行 |
| `display.hide_internal_commands` | true | 隐藏 `mkdir -p` 和 Verilator 临时依赖文件清理命令 |
| `display.align_columns` | true | 标签对齐，终端宽度不足 40 列时缩减空白 |
| `display.hyperlinks` | false | TTY 中为能定位的文件添加 OSC 8 链接。生成中的文件可能尚不存在 |
| `diagnostics.label` | true | 对已识别诊断加严重程度标签 |

诊断上下文直接来自工具。不会打开报错源文件来重建代码，也不会重新编号、删除帮助行或自行改写错误码。配置里的 `NO_COLOR` 控制范围仅为 BuildLens 主动加入的颜色。原始字节透传区间可能包含子程序自己打印的控制序列。

`[tools]` 使用布尔值，缺省为开启。`make` 同时控制 `gmake`，`gcc` 对应 `gcc/cc`，`gxx` 对应 `g++/c++`，`clangxx` 对应 `clang++`。交叉编译器沿用对应工具名。其他入口通常按[命令名](../integrations/tools.txt)配置，例如在 `[tools]` 下写 `tsc = false` 或 `"nvc++" = false`，特殊字符需要 TOML 引号。可参考[配置示例](../config.example.toml)。工具级关闭会对直接调用走透明执行，Make 内识别到的对应命令回显也保留。Make 产生的共享诊断没有稳定的子进程标识，仍可能加诊断标签。

## 主题和扩展

minimal 左对齐，kernel 右对齐，cargo 使用方括号，monochrome 关闭新增颜色，catppuccin 使用柔和的 256 色。custom 允许在 `[colors]` 中指定标签的 0 至 255 色号。没有设置的标签沿用基础色。仅着色标签，不改变背景。下例是对默认文件相关段落的修改，避免重复声明同名 TOML 表。

```toml
[general]
theme = "custom"

[colors]
CC = 33
CXX = 33
RTL = 44
ERROR = 196

[[rules]]
pattern = '^Generating HDL file (.+)$'
label = "GEN"
```

规则适用于尚未识别的非缩进构建行和 `--filter` 离线输入。使用 Rust regex 语法，先匹配的规则胜出，第一捕获组为显示内容。表达式以 `^` 开头，最长 4096 字节，最多 64 条。标签限 1 至 8 位英文大写字母或数字。避免针对任意程序常见文本编写宽泛规则。建议先用 `printf '%s\n' 'Generating HDL file rtl/top.v' | buildlens --filter` 测试。规则不执行命令。

## 详细模式配色

`--verbose` 使用现有主题和 `NO_COLOR`，关闭颜色后仍保留缩进和续行。自定义主题在已有 `[colors]` 表中可额外指定下列键。输入文件路径默认使用终端前景色。

| 键 | 参数类型 | 默认颜色 |
| --- | --- | --- |
| `INCLUDE` | `-I`、`-isystem` 等搜索路径 | 蓝色 |
| `DEFINE` | `-D`、`-U` 等宏定义 | 紫色 |
| `WARNFLAG` | `-Wall`、`-Wno-*` 等警告开关 | 灰色 |
| `LIB` | `-L`、`-l`、`-Wl,` 与转交给链接器的参数 | 青色 |
| `OUTPUT` | `-o`、`--Mdir` 和输出位置 | 绿色 |
| `OPTION` | 优化、语言和其他选项 | 青色 |
| `AUX` | 子 Make 目录、转交前缀及报告详情 | 灰色 |

## 日志和隐私

默认 `logging.enabled = false`，不会自动把构建行写入磁盘。开启后，格式化进程按读取顺序记录子进程的原始 stdout 与 stderr 字节。可能包含路径、编译参数、凭据和运行输出，未做脱敏。不记录键盘输入，但程序自身打印的输入回显也可能被记录。直接执行和离线回放不创建日志。

- 默认目录为 `~/.local/state/buildlens/logs/`，也可以使用绝对路径形式的 `XDG_STATE_HOME`。目录必须由当前用户拥有且不向组或其他人开放，新建目录使用 0700。
- 文件使用 0600 和排他创建。`max_files` 默认为 10，范围 1 至 100。`max_bytes` 默认为 4194304，单文件范围 1 至 67108864 字节。到达上限后停止写该文件，不影响实时显示。
- 仅轮换符合 BuildLens 日志格式的普通文件。日志失败时提示并继续构建。卸载保留这些日志，处理敏感项目后请按需自行归档或删除。
