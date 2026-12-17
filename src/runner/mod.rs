mod log;
mod signal;
mod stream;
pub mod terminal;
use crate::{
    config::Config,
    event::Event,
    formatter::{Mode, Renderer},
    parser::command::{self, tool_name},
};
use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, IsTerminal, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::process::{CommandExt, ExitStatusExt},
    },
    path::Path,
    process::{Child, Command, ExitStatus},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use stream::Stream;

pub fn raw(args: &[OsString]) -> i32 {
    let e = Command::new(&args[0]).args(&args[1..]).exec();
    spawn_error(&args[0], e)
}
fn spawn_error(name: &OsString, e: io::Error) -> i32 {
    eprintln!("buildlens: {} — {e}", name.to_string_lossy());
    if e.kind() == io::ErrorKind::NotFound {
        127
    } else {
        126
    }
}

pub fn filter(cfg: &Config, mode: Mode) -> io::Result<()> {
    let mut r = Renderer::new(
        cfg,
        mode,
        io::stdout().is_terminal(),
        terminal::size().ws_col,
        false,
    );
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    let mut stream = Stream::new(true, false);
    let mut buf = [0; 16384];
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        stream.feed(&buf[..n], &mut out, &mut r, Duration::ZERO)?;
        out.flush()?;
    }
    stream.flush(&mut out)
}

fn passthrough(tool: &str, a: &[String]) -> bool {
    let has = |words: &[&str]| a.iter().any(|w| words.contains(&w.as_str()));
    if has(&[
        "--help",
        "--version",
        "-help",
        "--print",
        "-dumpmachine",
        "-dumpversion",
        "-print-search-dirs",
        "--list",
        "--print-data-base",
        "--dry-run",
        "--question",
        "--just-print",
        "--recon",
        "--touch",
        "--trace",
        "--json",
        "--completion",
    ]) || (has(&["-V"]) && !matches!(tool, "glslang" | "glslangValidator"))
        || a.iter().any(|s| {
            s.starts_with("--message-format")
                || s.starts_with("--error-format")
                || s.starts_with("-fdiagnostics-format=")
        })
    {
        return true;
    }
    if a.iter().any(|s| {
        matches!(
            s.as_str(),
            "--watch"
                | "-watch"
                | "--machine"
                | "--outputjson"
                | "--json-output"
                | "--porcelain"
                | "--stdio"
        ) || s.starts_with("--output-format=json")
            || s.starts_with("--format=json")
    }) {
        return true;
    }
    if let Some(action) = crate::parser::toolchains::classify(tool, a) {
        return action == Event::Raw;
    }
    match tool {
        "make" | "gmake" | "ninja" => has(&[
            "-n",
            "-t",
            "-p",
            "-q",
            "-v",
            "-d",
            "--debug",
            "--debugger",
            "menuconfig",
            "nconfig",
            "xconfig",
            "gdb",
            "gdbserver",
            "debug",
            "lldb",
            "monitor",
            "shell",
            "repl",
        ]),
        "cargo" => {
            !has(&[
                "build", "b", "check", "clippy", "doc", "rustc", "bench", "test", "clean",
                "install",
            ]) || has(&["run", "r", "--no-capture", "--nocapture"])
        }
        "cmake" => has(&["-E", "-P", "--find-package", "--system-information"]),
        "vvp" => true,
        "yosys" => a.is_empty() || has(&["-i", "--interactive", "console", "--shell"]),
        "gcc" | "clang" | "g++" | "clang++" | "c++" | "cc" | "ld" | "ar" | "as" | "objcopy"
        | "objdump" | "verilator" | "iverilog" | "rustc" | "verilator_bin" => false,
        _ => true,
    }
}

pub fn run(args: &[OsString], cfg: &Config, mode: Mode, force: bool, auto: bool) -> i32 {
    let tty = terminal::interactive();
    if (!tty && !force)
        || env::var_os("BUILDLENS_ACTIVE").is_some()
        || (auto
            && (env::var_os("CI").is_some()
                || env::var_os("MAKELEVEL").is_some()
                || !cfg.general.enabled))
    {
        return raw(args);
    }
    let Some(words) = args
        .iter()
        .map(|s| s.to_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
    else {
        return raw(args);
    };
    let tool = tool_name(&words[0]);
    let a = &words[1..];
    if !cfg.enabled_for(tool) || passthrough(tool, a) {
        return raw(args);
    }
    let build = crate::parser::toolchains::classify(tool, a).is_some()
        || matches!(
            tool,
            "make"
                | "gmake"
                | "cmake"
                | "ninja"
                | "cargo"
                | "yosys"
                | "verilator"
                | "verilator_bin"
        );
    let run_target = a.iter().any(|v| {
        matches!(
            v.as_str(),
            "run" | "sim" | "simulate" | "test" | "check-run" | "interactive"
        ) || v.starts_with("run-")
    });
    let (Ok((out, stdout)), Ok((err, stderr))) = (terminal::channel(tty), terminal::channel(tty))
    else {
        return raw(args);
    };
    if signal::install().is_err() {
        return raw(args);
    }
    let start = Instant::now();
    let child = Command::new(&args[0])
        .args(&args[1..])
        .env("BUILDLENS_ACTIVE", "1")
        .stdout(stdout)
        .stderr(stderr)
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return spawn_error(&args[0], e),
    };
    let mut r = Renderer::new(cfg, mode, tty, terminal::size().ws_col, run_target);
    let mut log = if cfg.logging.enabled {
        log::Log::create(&cfg.logging)
            .map_err(|e| eprintln!("buildlens: 无法记录日志 — {e}"))
            .ok()
    } else {
        None
    };
    if !matches!(tool, "make" | "gmake" | "ninja" | "cargo" | "cmake")
        && let event @ Event::Action { .. } = command::direct(&words)
    {
        // The invoking shell has already removed quotes. Requote direct argv
        // only for display. No output from a response file is substituted.
        let echoed =
            if mode == Mode::Verbose && !words.iter().any(|s| s.chars().any(char::is_control)) {
                format!("{}\n", shell_words::join(&words))
            } else {
                String::new()
            };
        let _ = r.emit(&mut io::stderr(), event, echoed.as_bytes());
    }
    let streams = [Stream::new(false, !build), Stream::new(!run_target, false)];
    let status = pump(&mut child, [out, err], streams, &mut r, &mut log, start);
    let status = match status {
        Ok(s) => s,
        Err(e) => {
            eprintln!("buildlens: 输出转发失败 — {e}");
            match child.wait() {
                Ok(s) => s,
                Err(_) => return 125,
            }
        }
    };
    let code = status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0));
    let _ = r.finish(&mut io::stderr(), code, start.elapsed());
    if let Some(sig) = status.signal() {
        signal::exit_signal(sig)
    }
    code
}

// For @-silent recipes, use a *live* local executable, never the last link
// command, as evidence. procfs is optional. No command line or environment is read.
fn local_program(pid: u32) -> Option<String> {
    let root = env::current_dir().ok()?;
    if root == Path::new("/") {
        return None;
    }
    let children = fs::read_to_string(format!("/proc/{pid}/task/{pid}/children")).ok()?;
    let mut candidates = children.split_ascii_whitespace();
    let child = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    let exe = fs::read_link(format!("/proc/{child}/exe")).ok()?;
    if !exe.starts_with(&root) {
        return None;
    }
    Some(exe.to_str()?.to_owned())
}
fn pump(
    child: &mut Child,
    mut files: [fs::File; 2],
    mut streams: [Stream; 2],
    r: &mut Renderer<'_>,
    log: &mut Option<log::Log>,
    start: Instant,
) -> io::Result<ExitStatus> {
    // A pidfd wakes poll immediately even when a background process inherited
    // the output descriptors. Older kernels use the bounded polling fallback.
    // SAFETY: pid is our unreaped child. A successful syscall returns a new fd.
    let child_fd = unsafe {
        let fd = libc::syscall(libc::SYS_pidfd_open, child.id(), 0) as i32;
        (fd >= 0).then(|| OwnedFd::from_raw_fd(fd))
    };
    let mut fds = [
        files[0].as_raw_fd(),
        files[1].as_raw_fd(),
        child_fd.as_ref().map_or(-1, AsRawFd::as_raw_fd),
    ]
    .map(|fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    });
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let mut outputs: [&mut dyn Write; 2] = [&mut stdout, &mut stderr];
    let mut buf = [0u8; 32768];
    let mut status = None;
    loop {
        if status.is_none() {
            signal::forward(child.id());
            status = child.try_wait()?;
            if status.is_some() {
                fds[2].fd = -1;
            }
        }
        if signal::RESIZED.swap(false, Ordering::Relaxed) {
            let size = terminal::size();
            r.cols = size.ws_col;
            for fd in &fds[..2] {
                if fd.fd >= 0 {
                    terminal::resize(fd.fd, &size)
                }
            }
        }
        if fds[..2].iter().all(|fd| fd.fd < 0) && status.is_some() {
            break;
        }
        let timeout = if status.is_some() {
            0
        } else if streams.iter().any(Stream::waiting) {
            25
        } else {
            60
        };
        // SAFETY: the two channels and the optional pidfd live across poll.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) };
        if n < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        // A background descendant may keep the slave open after Make exits.
        // Drain ready data but never block waiting for a leaked writer.
        if n == 0 && status.is_some() {
            break;
        }
        for i in 0..2 {
            if fds[i].revents != 0 {
                let count = match files[i].read(&mut buf) {
                    Ok(n) => n,
                    Err(e) if e.raw_os_error() == Some(libc::EIO) => 0,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                };
                if count == 0 {
                    fds[i].fd = -1;
                    streams[i].flush(&mut outputs[i])?;
                    continue;
                }
                let bytes = &buf[..count];
                if let Some(l) = log
                    && let Err(e) = l.record(bytes)
                {
                    let _ = writeln!(outputs[1], "buildlens: 日志写入失败 — {e}");
                    *log = None;
                }
                if r.run_target
                    && !r.running
                    && status.is_none()
                    && r.pending_run.is_none()
                    && let Some(name) = local_program(child.id())
                {
                    for j in 0..2 {
                        streams[j].flush(&mut outputs[j])?
                    }
                    r.first_output(&mut outputs[i], &name, start.elapsed())?;
                }
                streams[i].feed(bytes, &mut outputs[i], r, start.elapsed())?;
            }
            streams[i].idle(&mut outputs[i])?;
        }
    }
    for i in 0..2 {
        streams[i].flush(&mut outputs[i])?;
        outputs[i].flush()?
    }
    match status {
        Some(s) => Ok(s),
        None => child.wait(),
    }
}
