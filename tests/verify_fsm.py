#!/usr/bin/env python3
"""Opt-in real ysyx/digital_lab/fsm validation. Use only a trusted checkout."""
import argparse
import errno
import hashlib
import os
from pathlib import Path
import pty
import select
import shutil
import signal
import tempfile
import time

parser = argparse.ArgumentParser()
parser.add_argument("workbench", type=Path, help="trusted ysyx-workbench")
parser.add_argument("--run-headless", action="store_true", help="probe both make run targets via SDL dummy, then send Ctrl+C")
parser.add_argument("--bin", type=Path, default=Path(__file__).resolve().parents[1]/"target/release/buildlens")
args = parser.parse_args()
bl = args.bin.resolve(strict=True)


def copy_tree(source, target, names):
    target.mkdir()
    for name in names:
        src=source/name
        if src.is_symlink() or any(p.is_symlink() for p in src.rglob("*")):
            raise RuntimeError(f"Refusing a linked input {src}")
        if src.is_file():
            shutil.copyfile(src,target/name)
        else:
            shutil.copytree(src,target/name)


def tty(cmd, cwd, env, probe=False):
    """Own a separate PTY and process group, including for the raw baseline."""
    start=time.monotonic()
    pid,fd=pty.fork()
    if pid==0:
        try:
            os.chdir(cwd)
            os.execvpe(str(cmd[0]),[str(a) for a in cmd],env)
        finally:
            os._exit(127)
    data=bytearray()
    status=None
    seen=None
    sent=False
    limit=10 if probe else 180
    try:
        while time.monotonic()-start<limit:
            if select.select([fd],[],[],0.05)[0]:
                try:
                    chunk=os.read(fd,65536)
                except OSError as e:
                    if e.errno!=errno.EIO:
                        raise
                    break
                if not chunk:
                    break
                data.extend(chunk)
            if probe and not sent:
                # Read only this test's own process tree.
                todo=[pid]
                alive=False
                while todo:
                    p=todo.pop()
                    try:
                        if os.readlink(f"/proc/{p}/exe")==str(cwd/"build/top"):
                            alive=True
                        todo.extend(Path(f"/proc/{p}/task/{p}/children").read_text().split())
                    except FileNotFoundError:
                        pass
                if alive:
                    seen=seen or time.monotonic()
                    if time.monotonic()-seen>=0.8:
                        os.write(fd,b"\x03")
                        sent=True
        else:
            raise TimeoutError((cmd,bytes(data[-700:])))
        _,status=os.waitpid(pid,0)
    finally:
        if status is None:
            try:
                os.killpg(pid,signal.SIGKILL)
            except ProcessLookupError:
                pass
            os.waitpid(pid,0)
        os.close(fd)
    if probe and not sent:
        raise RuntimeError(("No live NVBoard process",bytes(data[-700:])))
    return os.waitstatus_to_exitcode(status),bytes(data).replace(b"\r\n",b"\n"),time.monotonic()-start


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


with tempfile.TemporaryDirectory(prefix="buildlens-fsm-") as tmp:
    root=Path(tmp)
    fsm,board=root/"fsm",root/"nvboard"
    copy_tree(args.workbench/"digital_lab/fsm",fsm,["Makefile","constr","csrc","vsrc"])
    copy_tree(args.workbench/"nvboard",board,["board","include","src","usr","resources","scripts"])
    (root/"home").mkdir()
    env=dict(os.environ, HOME=str(root/"home"), XDG_CONFIG_HOME=str(root/"home/.config"),
             NVBOARD_HOME=str(board), SHELL="/bin/sh", TERM="xterm-256color",
             SDL_VIDEODRIVER="dummy", SDL_AUDIODRIVER="dummy", SDL_RENDER_DRIVER="software", NO_COLOR="1")
    for key in ("MAKEFLAGS","GNUMAKEFLAGS","MAKELEVEL","MFLAGS","BUILDLENS_ACTIVE","CI","NEMU_HOME","YSYX_HOME","AM_HOME"):
        env.pop(key,None)
    outputs=[]
    for label,prefix in [("raw",[]),("wrapped",[bl])]:
        code,data,elapsed=tty([*prefix,"make","-j4"],fsm,env)
        print(f"{label} exit={code} seconds={elapsed:.3f} bytes={len(data)}",flush=True)
        if code!=0:
            raise RuntimeError(data[-1800:])
        assert str(board/"build/nvboard.a") in (fsm/"build/obj_dir/Vtop.mk").read_text()
        sha_pair=(sha(board/"build/nvboard.a"),sha(fsm/"build/top"))
        print("SHA256 nvboard.a, top", *sha_pair,flush=True)
        outputs.append(sha_pair)
        for line in data.decode(errors="replace").splitlines():
            if label=="wrapped" or line.startswith(("python3 ","verilator ","g++    auto_bind.o")):
                print(line.replace(tmp,"<tmp>"),flush=True)
        if label=="raw":
            (fsm/"build").rename(root/"raw-fsm")
            (board/"build").rename(root/"raw-nvboard")
    assert outputs[0]==outputs[1],outputs
    for old,new in [(root/"raw-fsm/top",fsm/"build/top"),(root/"raw-nvboard/nvboard.a",board/"build/nvboard.a")]:
        assert old.read_bytes()==new.read_bytes()
    print("PASS identical executable and archive",flush=True)
    if args.run_headless:
        statuses=[]
        for prefix in ([],[bl]):
            code,data,elapsed=tty([*prefix,"make","run"],fsm,env,True)
            statuses.append(code)
            print("SDL dummy, live build/top, Ctrl+C",code,round(elapsed,3),data[-300:],flush=True)
        assert statuses[0]==statuses[1],statuses
