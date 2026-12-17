use crate::{config::Config, formatter::Mode, manage, runner};
use std::{env, ffi::OsString, io};
const HELP: &str = r#"BuildLens · 统一构建日志
  buildlens [--raw|--verbose|--quiet|--errors-only] [--format] [--full-paths] [--] 命令 [参数...]
  buildlens --filter                 从标准输入解析已有日志
  buildlens enable|disable|status|doctor|config|install|uninstall
  buildlens --version | --list-tools
默认只在前台终端中格式化。--format 可显式对非终端构建使用管道解析。
--raw 原样执行，--verbose 分色并按类别缩进完整命令，保留参数原序，--quiet 隐藏构建动作，
--errors-only 另隐藏已识别的警告标题和总结，未知行与诊断上下文始终保留。"#;

pub fn main() -> io::Result<i32> {
    let mut args = env::args_os().skip(1).peekable();
    let (mut auto, mut force, mut filter, mut raw, mut full) = (false, false, false, false, false);
    let mut mode = Mode::Normal;
    while let Some(a) = args.peek().and_then(|s| s.to_str()) {
        match a {
            "--list-tools" => {
                for tool in crate::parser::toolchains::TOOLS.split_whitespace() {
                    println!("{tool}")
                }
                return Ok(0);
            }
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(0);
            }
            "-V" | "--version" => {
                println!("buildlens {}", env!("CARGO_PKG_VERSION"));
                return Ok(0);
            }
            "--" => {
                args.next();
                break;
            }
            "--auto" => auto = true,
            "--format" => force = true,
            "--filter" => filter = true,
            "--raw" => raw = true,
            "--full-paths" => full = true,
            "--quiet" => mode = Mode::Quiet,
            "--verbose" => mode = Mode::Verbose,
            "--errors-only" => mode = Mode::ErrorsOnly,
            "enable" | "disable" | "status" | "doctor" | "config" | "install" | "uninstall"
                if !raw && !filter && !auto =>
            {
                let cmd = a.to_owned();
                if args.count() != 1 {
                    return Err(io::Error::other("管理命令不接受额外参数"));
                }
                match cmd.as_str() {
                    "install" => manage::install()?,
                    "uninstall" => manage::uninstall()?,
                    "enable" | "disable" => manage::set_enabled(cmd == "enable")?,
                    _ => manage::show(&cmd)?,
                }
                return Ok(0);
            }
            s if s.starts_with('-') => {
                return Err(io::Error::other(format!("未知选项 {s}，参见 --help")));
            }
            _ => break,
        }
        args.next();
    }
    let args: Vec<OsString> = args.collect();
    if filter && (!args.is_empty() || raw) {
        return Err(io::Error::other(
            "--filter 只从标准输入读取，不接受命令或 --raw",
        ));
    }
    if !filter && args.is_empty() {
        println!("{HELP}");
        return Ok(2);
    }
    if raw {
        return Ok(runner::raw(&args));
    }
    let mut cfg = match Config::load() {
        Ok(c) => c,
        Err(e) if !filter => {
            eprintln!("buildlens: 配置无效，直通原始命令 — {e}");
            return Ok(runner::raw(&args));
        }
        Err(e) => return Err(io::Error::other(e)),
    };
    if full {
        cfg.display.shorten_paths = false
    }
    if filter {
        runner::filter(&cfg, mode)?;
        return Ok(0);
    }
    Ok(runner::run(&args, &cfg, mode, force, auto))
}
