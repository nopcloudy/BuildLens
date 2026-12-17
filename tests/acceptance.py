#!/usr/bin/env python3
"""Real compiler/terminal acceptance suite. Python is only a development dependency."""
import errno
import hashlib
import os
from pathlib import Path
import pty
import re
import select
import shutil
import signal
import statistics
import subprocess as sp
import tempfile
import time

BL = Path(os.environ.get("TEST_BUILDLENS", Path(__file__).resolve().parents[1] / "target/release/buildlens")).resolve()
TMP = tempfile.TemporaryDirectory(prefix="buildlens-accept-")
ROOT = Path(TMP.name)
HOME = ROOT / "home"
HOME.mkdir()
ENV = dict(os.environ, HOME=str(HOME), XDG_CONFIG_HOME=str(HOME / ".config"),
           XDG_STATE_HOME=str(HOME / ".local/state"), LC_ALL="C", TERM="xterm-256color",
           NO_COLOR="1", PATH=f"{HOME}/.local/bin:{os.environ['PATH']}")
for name in ("CI", "MAKEFLAGS", "MAKELEVEL", "MFLAGS", "BUILDLENS_ACTIVE", "GNUMAKEFLAGS", "XDG_DATA_HOME"):
    ENV.pop(name, None)
PASSED = []
SKIPPED = []


def write(name, data):
    path = ROOT / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(data)
    return path


def run(*args, expected=0, stdin=b"", env=None, cwd=ROOT, timeout=45):
    p = sp.run(args, cwd=cwd, input=stdin, env=env or ENV, capture_output=True, timeout=timeout)
    if expected is not None:
        assert p.returncode == expected, (args, p.returncode, p.stdout[-800:], p.stderr[-1400:])
    return p


def check(name):
    PASSED.append(name)
    print("ok", len(PASSED), name, flush=True)


def skip(name):
    SKIPPED.append(name)
    print("SKIP", name, flush=True)


def tty(*args, replies=(), env=None, timeout=15):
    """Fork a real controlling PTY. Never send a signal to the developer's process group."""
    pid, fd = pty.fork()
    if pid == 0:
        # A non-interactive shell can start this suite in the background with
        # SIGINT and SIGQUIT ignored. Model a fresh foreground job in the PTY.
        for sig in (signal.SIGINT, signal.SIGQUIT):
            signal.signal(sig, signal.SIG_DFL)
        os.chdir(ROOT)
        os.execvpe(str(args[0]), [str(x) for x in args], env or ENV)
    end = time.monotonic() + timeout
    chunks = bytearray()
    sent = 0
    status = None
    try:
        while time.monotonic() < end:
            if select.select([fd], [], [], 0.06)[0]:
                try:
                    bs = os.read(fd, 65536)
                except OSError as e:
                    if e.errno != errno.EIO:
                        raise
                    break
                if not bs:
                    break
                chunks.extend(bs)
                if sent < len(replies) and replies[sent][0] in chunks:
                    os.write(fd, replies[sent][1])
                    sent += 1
        else:
            raise TimeoutError((args, bytes(chunks[-700:])))
        _, status = os.waitpid(pid, 0)
    finally:
        if status is None:
            try:
                os.killpg(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)
        os.close(fd)
    assert sent == len(replies), bytes(chunks[-700:])
    return os.waitstatus_to_exitcode(status), bytes(chunks).replace(b"\r\n", b"\n")


def digest(name):
    return hashlib.sha256((ROOT / name).read_bytes()).hexdigest()


def product(dest, *args, tag=None):
    raw = run(*args)
    expected = digest(dest)
    (ROOT / dest).unlink()
    wrapped = run(BL, "--format", *args)
    assert expected == digest(dest) and raw.returncode == wrapped.returncode
    if tag:
        assert tag in wrapped.stderr + wrapped.stdout, (args, wrapped.stderr, wrapped.stdout)
    return wrapped


def diagnostic(expect_fail, match, *args):
    raw = run(*args, expected=None)
    w = run(BL, "--format", *args, expected=raw.returncode)
    assert bool(raw.returncode) == expect_fail, (args, raw.stderr)
    assert match in w.stderr + w.stdout, (args, w.stdout, w.stderr)
    for line in raw.stderr.splitlines():
        # Different temporary object names may be allocated by a linker.
        line = re.sub(rb"/tmp/cc\w+\.o", b"TMP.o", line)
        err = re.sub(rb"/tmp/cc\w+\.o", b"TMP.o", w.stderr)
        assert not line or line in err, (line, err[-1800:])
    return w


def compile_tests():
    write("hello.c", "int main(void){return 0;}\n")
    write("start.cpp", "int f(); int main(){return f();}\n")
    write("lib.cpp", "int f(){return 0;}\n")
    product("hello.o", "gcc", "-O2", "-c", "hello.c", "-o", "hello.o", tag=b"CC ")
    check("GCC single file, matching object")
    product("cpp", "g++", "start.cpp", "lib.cpp", "-o", "cpp", tag=b"LINK ")
    check("G++ multiple files, matching executable")
    for tool, src, tag in [("clang", "hello.c", b"CC "), ("clang++", "lib.cpp", b"CXX "),
                           ("riscv64-linux-gnu-gcc", "hello.c", b"CC ")]:
        if shutil.which(tool):
            product("out.o", tool, "-c", src, "-o", "out.o", tag=tag)
            check(tool)
        else:
            skip(tool)
    product("libhello.a", "ar", "rcs", "libhello.a", "hello.o", tag=b"AR ")
    product("partial.o", "ld", "-r", "hello.o", "-o", "partial.o", tag=b"LD ")
    product("hello.bin", "objcopy", "-O", "binary", "hello.o", "hello.bin", tag=b"COPY ")
    assert run("objdump", "-d", "hello.o").stdout == run(BL, "--format", "objdump", "-d", "hello.o").stdout
    check("GNU ar, ld, objcopy, objdump")
    write("中文 路径/控制 单元.c", "int v(void){return 4;}\n")
    path = "中文 路径/控制 单元.c"
    product("ch.o", "gcc", "-c", path, "-o", "ch.o", tag=path.encode())
    write("args.rsp", "-O2 -c '中文 路径/控制 单元.c' -o ch.o\n")
    product("ch.o", "gcc", "@args.rsp", tag=path.encode())
    # A recorded command must not cause the filter to read the response file.
    assert run(BL,"--filter",stdin=b"gcc @args.rsp\n").stdout == b"gcc @args.rsp\n"
    check("Chinese and spaces, real response file")
    write("warn.c", "int f(void){int unused; return 0;}\n")
    write("bad.c", "int f(void){ return missing; }\n")
    write("link.c", "int missing(void); int main(void){ return missing(); }\n")
    write("bad.cpp", "template<class T> void f(T v){v.missing();}\nint main(){ f(1); }\n")
    diagnostic(False, b"WARNING", "gcc", "-Wall", "-c", "warn.c")
    check("warning text, source, caret, option")
    diagnostic(True, b"ERROR", "gcc", "-c", "bad.c")
    check("compiler error and exit status")
    diagnostic(True, b"ERROR", "gcc", "link.c")
    check("link failure and collect2 context")
    diagnostic(True, b"ERROR", "g++", "-c", "bad.cpp")
    check("C++ template multi-line context")
    color = run(BL, "--format", "gcc", "-fdiagnostics-color=always", "-Wall", "-c", "warn.c")
    assert b"WARNING" in color.stderr and b"unused" in color.stderr and b"^" in color.stderr
    check("forced ANSI diagnostics")


def make_tests():
    write("sub/Makefile", "all:\n\t@echo JOBSERVER=$(MAKEFLAGS)\n\tgcc -c ../hello.c -o nested.o\n")
    write("bad.mk", "this is not a recipe\n")
    write("Makefile", """.PHONY: all nested parallel run interactive stall text bytes noisy good direct sleepy
all:
	gcc -O2 -Iinclude -Wall -c hello.c -o hello.o
	gcc hello.o -o app
nested:
	$(MAKE) -C sub
parallel: p1 p2 p3 p4 p5 p6 p7 p8
p%:
	gcc -c hello.c -o $@.o
run:
	@./prompt
interactive:
	./prompt
stall:
	@python3 -c 'import time; print("INTERRUPT_ME",flush=True); time.sleep(30)'
text:
	@echo 'ERROR application output'
	@echo 'RUN same text'
	@echo '  CXX       already.cpp'
bytes:
	@printf '\\377\\376\\n'
noisy:
	@python3 noisy.py
good:
	@:
direct:
	@echo "stdout"
	@echo "stderr" >&2
sleepy:
	@echo EARLY
	@sleep 0.4
	@echo LATE
""")
    p = product("app", "make", tag=b"CC ")
    assert b"LINK" in p.stdout
    check("GNU Make, matching binary")
    for kind in ("fifo", "pipe"):
        p = run(BL, "--format", "make", "-j4", "--jobserver-style=" + kind, "nested")
        assert b"--jobserver-auth=" in p.stdout and b"jobserver unavailable" not in p.stderr and p.stderr.count(b"SUCCESS") == 1, (p.stdout, p.stderr)
    check("recursive Make and pipe/FIFO jobserver")
    p = run(BL, "--format", "make", "-j16", "parallel")
    assert p.stdout.count(b"CC ") == 8 and b"/8]" not in p.stdout
    check("parallel -j16 without fabricated counts")
    diagnostic(True, b"ERROR", "make", "-f", "bad.mk")
    check("Makefile error")
    for name in ("text", "bytes"):
        raw = run("make", name)
        w = run(BL, "--format", "make", name)
        assert raw.stdout == w.stdout
    check("non-UTF-8, concise and normal program text")
    raw = run("make", "direct")
    w = run(BL, "make", "direct")
    assert (raw.stdout,raw.stderr) == (w.stdout,w.stderr) == (b"stdout\n",b"stderr\n")
    check("unmodified redirection and stderr")
    write("noisy.py", "import os\nfor _ in range(512):\n for fd in (1,2): os.write(fd,b'x'*4095+b'\\n')\n")
    p = run(BL, "--format", "make", "noisy")
    expected = (b"x"*4095+b"\n") * 512
    assert p.stdout == expected and p.stderr.startswith(expected), (len(p.stdout),len(p.stderr))
    check("simultaneous 2 MiB per stream")
    for count in (6000, 12000):
        write("huge.mk", "all:\n\tgcc " + "-Iabc "*count + "-c hello.c -o huge.o\n")
        raw = run("make", "-f", "huge.mk", expected=None)
        p = run(BL, "--format", "make", "-f", "huge.mk", expected=raw.returncode)
        assert p.stdout == b"  CC        hello.c\n", p.stdout[:300]
        assert all(line in p.stderr for line in raw.stderr.splitlines())
        assert count != 6000 or not p.returncode
    check("long actual compiler command")
    p = sp.Popen([BL, "--format", "make", "sleepy"], cwd=ROOT, env=ENV, stdout=sp.PIPE, stderr=sp.PIPE)
    assert select.select([p.stdout], [], [], 0.3)[0] and p.stdout.readline() == b"EARLY\n" and p.poll() is None
    assert b"LATE" in p.communicate(timeout=3)[0]
    check("live streaming before exit")


def interactive_tests():
    write("prompt.c", r'''#include <stdio.h>
#include <unistd.h>
int main(void){
    if (!isatty(0)||!isatty(1)||!isatty(2)) return 4;
    char data[100]; printf("prompt> "); fflush(stdout);
    if(!fgets(data,sizeof(data),stdin)) return 5;
    printf("ERROR program: %sRUN normal\ngcc -c simulated.c\n",data);
    fprintf(stderr,"program-stderr\n");
    return 0;
}
''')
    run("gcc", "prompt.c", "-o", "prompt")
    for command in [("make", "run"), (BL, "make", "run"),(BL, "make", "interactive"),
                    (BL, "--verbose", "make", "run"), (BL, "--verbose", "make", "interactive")]:
        status, out = tty(*command, replies=[(b"prompt> ", b"ack\n")])
        assert status == 0 and b"ERROR program: ack\nRUN normal\ngcc -c simulated.c\n" in out and b"program-stderr" in out, (command, out)
        if command[0] == BL and command[-1]=="run":
            assert b"first output" in out and b"TIME" in out and b"SUCCESS" in out, out
    check("make run @silent executable, no-newline prompt, terminal stdin, ordinary output")
    for command in [("make", "stall"), (BL,"make", "stall")]:
        status, out = tty(*command,replies=[(b"INTERRUPT_ME",b"\x03")],timeout=5)
        assert status in (-2,130), (status,out)
    check("terminal Ctrl+C for foreground jobs")
    if shutil.which("gdb"):
        write("debug.mk", "gdb:\n\t@gdb -q -nx -batch -ex 'show version' ./prompt\n")
        status,out=tty(BL,"make","-f","debug.mk","gdb")
        assert status==0 and b"GNU gdb" in out and b"SUCCESS" not in out, out
        check("GDB batch target transparent bypass")
    else:
        skip("GDB")
    write("exit/make", "#!/bin/sh\nexit 37\n").chmod(0o700)
    assert run(BL, "--format", ROOT/"exit/make", expected=37).returncode == 37
    check("exact nonstandard exit code 37 through runner")


def hdl_tests():
    write("ok.sv", "module ok(input wire a,output wire b); assign b = a; endmodule\n")
    write("width.sv", "module width(input wire [7:0] a, output wire b); assign b = a; endmodule\n")
    write("bad.sv", "module bad(output wire a); assign a = missing; endmodule\n")
    if shutil.which("verilator"):
        p = run(BL, "--format", "verilator", "--cc", "ok.sv")
        assert b"RTL" in p.stderr and (ROOT/"obj_dir/Vok.cpp").is_file()
        check("Verilator RTL generation")
        diagnostic(False, b"%Warning-WIDTH", "verilator", "--lint-only", "-Wno-fatal", "width.sv")
        check("Verilator WIDTH family")
        diagnostic(True, b"%Error", "verilator", "--lint-only", "bad.sv")
        check("Verilator missing signal")
    else:
        skip("Verilator")
    if shutil.which("iverilog") and shutil.which("vvp"):
        write("show.v", 'module show; initial $display("RUN vvp ERROR data"); endmodule\n')
        p = run(BL,"--format","iverilog","-o","sim.vvp","show.v")
        assert b"RTL" in p.stderr
        assert run(BL,"--format","vvp","sim.vvp").stdout==b"RUN vvp ERROR data\n"
        write("invalid.v","module invalid; wire ; endmodule\n")
        diagnostic(True,b"syntax error","iverilog","invalid.v")
        check("Icarus Verilog and VVP simulation/error")
    else:
        skip("Icarus and VVP")


def secondary_tests():
    if shutil.which("cmake") and shutil.which("ninja"):
        write("CMakeLists.txt", "cmake_minimum_required(VERSION 3.16)\nproject(probe C)\nadd_executable(probe hello.c)\n")
        p = run(BL,"--format","cmake","-G","Ninja","-S",".","-B","out")
        assert b"CONFIG " in p.stdout
        p = run(BL,"--format","cmake","--build","out")
        assert b"CC " in p.stdout and b"LINK " in p.stdout and b"[2/2]" in p.stdout,p.stdout
        (ROOT/"out/probe").unlink()
        p = run(BL,"--format","ninja","-C","out")
        assert b"[1/1]" in p.stdout and b"LINK " in p.stdout,p.stdout
        check("CMake and Ninja real progress")
    if shutil.which("cargo") and shutil.which("rustc"):
        write("rust/Cargo.toml", '[package]\nname="probe"\nversion="0.1.0"\nedition="2021"\n')
        write("rust/src/main.rs","fn main() {}\n")
        p=run(BL,"--format","cargo","build","--offline",cwd=ROOT/"rust")
        assert b"BUILD" in p.stderr, p.stderr
        write("error.rs","fn main() { let x: i32 = false; }\n")
        diagnostic(True,b"error[E0308]","rustc","error.rs")
        check("Cargo and rustc diagnostics")


def fish_tests():
    if not shutil.which("fish"):
        skip("Fish")
        return
    conf = HOME/".config/buildlens/config.toml"
    original = write("home/.config/fish/conf.d/user.fish","function clang; echo USER_GRC; end\n")
    marker = original.read_bytes()
    installed = HOME/".local/bin/buildlens"
    script = HOME/".config/fish/conf.d/buildlens.fish"
    run(BL,"install")
    assert installed.is_file() and script.is_file() and conf.is_file()
    assert run("fish","-c","type -t make").stdout.strip()==b"file"
    check("noninteractive Fish bypass")
    def fish(cmd):
        ret, data = tty("fish","-i","-c",cmd)
        assert not ret, (cmd,data)
        return data
    data=fish("type -t make; make; clang; command make")
    assert b"function" in data and b"USER_GRC" in data and data.count(b"SUCCESS")==1 and data.count(b"gcc -O2")==1, data
    assert b"clang" in run(installed,"doctor").stdout
    check("Fish automatic wrapper, existing function and command bypass")
    data=fish("set -g tool before; source ~/.config/fish/conf.d/buildlens.fish; echo marker=$tool")
    assert b"marker=before" in data, data
    check("Fish integration preserves shell variables when re-sourced")
    data=fish("buildlens disable; make; buildlens enable; make")
    assert data.count(b"SUCCESS")==1 and data.count(b"gcc -O2")==1,data
    check("same-session disable/enable")
    data=fish("make | cat; make > raw.txt; make direct 2> raw.err; echo (make | count)")
    assert b"SUCCESS" not in data and b"gcc -O2" in data and (ROOT/"raw.txt").read_bytes().startswith(b"gcc -O2") and (ROOT/"raw.err").read_bytes()==b"stderr\n",data
    check("Fish pipe, substitution and redirected stdout/stderr")
    data=fish("make run </dev/null; echo probe_status=$status")
    assert b"SUCCESS" not in data and b"probe_status=2" in data,data
    data=fish("env CI=1 fish -i -c 'type -t make'")
    assert b"file" in data,data
    data=fish("gcc -c '中文 路径/控制 单元.c' -o 'test space.o'; complete -C 'make para'")
    assert (ROOT/"test space.o").exists() and b"parallel" in data,data
    check("CI, stdin redirection, argument integrity, Make completions")
    status,data=tty("fish","-i","-c","make run",replies=[(b"prompt> ",b"yes\n")])
    assert status==0 and b"ERROR program: yes" in data and b"first output" in data,data
    check("Fish make run PTY")
    default=conf.read_bytes()
    conf.write_text("[general]\ninvalid=")
    p=run(installed,"--format","make")
    assert b"gcc -O2" in p.stdout and b"config.toml" in p.stderr
    conf.write_text("[logging]\nenabled=true\nmax_files=2\nmax_bytes=23\n")
    for _ in range(3):
        run(installed,"--format","make","text")
    logs=list((HOME/".local/state/buildlens/logs").glob("*.log"))
    assert len(logs)==2 and all(f.stat().st_mode & 0o777==0o600 and f.stat().st_size==23 for f in logs),logs
    check("broken TOML fallback and bounded 0600 log rotation")
    for theme in ("kernel","minimal","cargo","monochrome","catppuccin","custom"):
        conf.write_text(f'[general]\ntheme="{theme}"\ncolor="always"\n[colors]\nCC=123\n')
        assert b"\x1b[" not in run(installed,"--format","make").stdout
        colors=ENV.copy()
        del colors["NO_COLOR"]
        p=run(installed,"--format","make",env=colors)
        assert (b"\x1b[" in p.stdout)==(theme!="monochrome"),(theme,p.stdout)
        if theme=="custom":
            assert b"38;5;123" in p.stdout
    check("six themes, custom color and NO_COLOR")
    conf.write_bytes(default)
    script.write_text("# user modified\n")
    run(installed,"uninstall",expected=2)
    assert installed.is_file() and script.read_text()=="# user modified\n"
    script.write_bytes((Path(__file__).resolve().parents[1]/"integrations/fish/buildlens.fish").read_bytes())
    run(installed,"uninstall")
    assert not installed.exists() and not script.exists() and original.read_bytes()==marker
    assert b"file" in fish("type -t make")
    check("safe uninstall, local edits protected and original Fish retained")


def benchmark():
    for args in [("make","good"),("gcc","-O2","-c","hello.c","-o","bench.o")]:
        samples=[[],[]]
        for i in range(14):
            for idx in (i%2,1-i%2):
                start=time.perf_counter()
                run(*(([BL,"--format"] if idx else []) + list(args)))
                if i>=2:
                    samples[idx].append(1000*(time.perf_counter()-start))
        a,b=map(statistics.median,samples)
        print(f"median, 12 warm pairs, pipes: {' '.join(args)} raw {a:.3f}ms wrapped {b:.3f}ms delta {b-a:+.3f}ms",flush=True)


if __name__=="__main__":
    compile_tests()
    make_tests()
    interactive_tests()
    hdl_tests()
    secondary_tests()
    fish_tests()
    benchmark()
    print(f"PASS {len(PASSED)}, SKIP {len(SKIPPED)} {SKIPPED}")

