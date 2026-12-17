#!/usr/bin/env python3
"""Real language probes. Missing compilers are reported as SKIP."""
import os, shutil, subprocess, tempfile
from pathlib import Path
bl = Path(__file__).resolve().parents[1] / "target/release/buildlens"
tmp = tempfile.TemporaryDirectory(prefix="bl-language-")
root = Path(tmp.name)
env = dict(os.environ, HOME=str(root), XDG_CONFIG_HOME=str(root / "config"), NO_COLOR="1",
           LC_ALL="C", GOCACHE=str(root/"cache"), npm_config_audit="false",npm_config_fund="false")
for name in ("BUILDLENS_ACTIVE","MAKELEVEL","MAKEFLAGS","CI"):
    env.pop(name,None)
ok,skip=[],[]
def probe(label, args, files=None, product=None, fail=False):
    if not shutil.which(args[0]):
        skip.append(args[0])
        return
    d=root/str(len(ok))
    d.mkdir()
    for name,text in (files or {}).items():
        (d/name).write_text(text)
    def run(argv):
        return subprocess.run(argv,cwd=d,env=env,capture_output=True,timeout=60)
    baseline=run(args)
    if product:
        assert (d/product).exists(),(args,baseline.stderr[-500:])
        (d/product).unlink()
    wrapped=run([bl,"--format",*args])
    text=wrapped.stdout+wrapped.stderr
    assert bool(baseline.returncode)==fail and baseline.returncode==wrapped.returncode,(args,baseline.returncode,text[-500:])
    if label:
        assert (b"  "+label.encode()+b" ") in text,(args,text[-800:])
    else:
        assert wrapped.stdout==baseline.stdout and wrapped.stderr==baseline.stderr,(args,text[-500:])
    if product:assert (d/product).exists(),args
    ok.append(args[0])
    print("ok",args[0],label or "raw",flush=True)
probe("JAVAC",["javac","Main.java"],{"Main.java":"class Main {}\n"},"Main.class")
probe("ERROR",["javac","Main.java"],{"Main.java":"class Main { int x = ; }\n"},fail=True)
probe("GO",["go","build","-o","demo","main.go"],{"main.go":"package main\nfunc main(){}\n"},"demo")
probe("ERROR",["go","build","bad.go"],{"bad.go":"package main\nfunc main(){missing()}\n"},fail=True)
probe("FC",["gfortran","-c","test.f90"],{"test.f90":"program test\nend program test\n"},"test.o")
probe("CHECK",["tsc","--noEmit","app.ts"],{"app.ts":"let n: number = 1;\n"})
probe("ERROR",["tsc","--noEmit","app.ts"],{"app.ts":"let n: number = 'oops';\n"},fail=True)
probe("PY",["python3","-m","py_compile","file.py"],{"file.py":"x = 1\n"})
probe("ERROR",["python3","-m","py_compile","file.py"],{"file.py":"if :\n"},fail=True)
probe("CHECK",["ruby","-c","demo.rb"],{"demo.rb":"puts 3\n"})
probe("CHECK",["node","--check","demo.js"],{"demo.js":"let x = 1;\n"})
probe("LUA",["luac","-o","out.luac","demo.lua"],{"demo.lua":"return 3\n"},"out.luac")
probe("PROTO",["protoc","--cpp_out=.","x.proto"],{"x.proto":'syntax="proto3"; message A {}\n'},"x.pb.cc")
for tool in ("glslangValidator","glslc"):
    probe("SHADER",[tool,"-V" if tool=="glslangValidator" else "-c","a.vert","-o","out.spv"],{"a.vert":"#version 450\nvoid main(){gl_Position=vec4(0.0);}\n"},"out.spv")
probe("BISON",["bison","-o","p.c","p.y"],{"p.y":"%%\nstart: 'a';\n%%\n"},"p.c")
probe("FLEX",["flex","a.l"],{"a.l":"%%\n[a-z]+ ;\n%%\n"},"lex.yy.c")
probe("TEX",["pdflatex","-interaction=nonstopmode","paper.tex"],{"paper.tex":r"\documentclass{article}\begin{document}Hello\end{document}"},"paper.pdf")
probe("BUILD",["npm","run","build"],{"package.json":'{"name":"demo","scripts":{"build":"echo success"}}'})
probe("CONFIG",["meson","setup","out"],{"meson.build":"project('demo')\n"})
probe(None,["python3","-c","print('gcc -c app.c')"])
probe(None,["node","-e","console.log('error: app')"])
probe(None,["go","run","main.go"],{"main.go":'package main\nfunc main(){println("gcc -c app.c")}\n'})
print("PASS",len(ok),"SKIP",skip)
