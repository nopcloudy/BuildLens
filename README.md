# BuildLens

**Read a build one step at a time.** BuildLens turns long compiler invocations into short, colored stages and keeps the original diagnostics and source context. It streams output as the tools run. Use it explicitly in a Linux terminal, or keep typing your usual commands in interactive Fish.

[简体中文](README.zh-CN.md) · [Command inventory](integrations/tools.txt) · [Test record](docs/validation.md) · [Contributing](CONTRIBUTING.md) · [MIT license](LICENSE)

```text
$ make -j8
  GEN       build/auto_bind.cpp
  RTL       vsrc/top.v  vsrc/alu.v
  CXX       csrc/main.cpp
  CXX       build/auto_bind.cpp
  AR        build/nvboard.a
  LINK      build/top
```

This abbreviated example shows the default view. No changes to the project's Makefile are required. The formatter is a standalone Rust binary. Python and Node.js are optional test tools.

## Install

### Arch Linux and CachyOS · install by name with paru

The package is available from this GitHub repository for x86_64. **AUR submission is pending.** To enable `paru -S buildlens`, add the following section to `~/.config/paru/paru.conf` once. If you use `PARU_CONF` or `XDG_CONFIG_HOME`, update the active user configuration instead. When creating a new configuration, start it with `Include = /etc/paru.conf` to retain the system settings. See the [full example](packaging/paru/paru.conf).

```ini
[buildlens-github]
Url = https://github.com/nopcloudy/BuildLens.git
Path = packaging/paru/buildlens
```

```sh
paru -Sy --pkgbuilds
paru -S buildlens
```

Review the repository changes when prompted. The first command refreshes PKGBUILD repositories. The second builds from the published source archive using the [package recipe](packaging/paru/buildlens/PKGBUILD). This source takes priority over the AUR for matching package names. To stop using it, remove the `[buildlens-github]` section. No changes to `pacman.conf` are required.

### Arch Linux and CachyOS · install a prebuilt package

Download the [Arch package](https://github.com/nopcloudy/BuildLens/releases/download/v0.3.0/buildlens-0.3.0-1-x86_64.pkg.tar.zst) from [v0.3.0](https://github.com/nopcloudy/BuildLens/releases/tag/v0.3.0), or run the commands below in an empty directory. They verify the SHA-256 digest before installing with [paru](https://github.com/Morganamilo/paru).

```sh
curl -fLO --retry 3 --retry-all-errors https://github.com/nopcloudy/BuildLens/releases/download/v0.3.0/buildlens-0.3.0-1-x86_64.pkg.tar.zst &&
echo 'e41f9418443c81027cb7516dc8248c4a694f02632020d3d472d86ef12b16f974  buildlens-0.3.0-1-x86_64.pkg.tar.zst' | sha256sum -c - &&
paru -U ./buildlens-0.3.0-1-x86_64.pkg.tar.zst
```

The package includes the binary and a vendor Fish script. Open a new interactive Fish session. Remove the package with `paru -R buildlens`. Use one installation method at a time. A previous user installation may take precedence on PATH.

To make a local package from a clean Git checkout on Arch, install `base-devel`, Git and Rust, then run `bash packaging/arch/release.sh`. The package, checksums and AUR submission files will be under `dist/`. For a release, the source archive must match the tagged commit. See the [release checklist](docs/publishing.md).

### User installation from source

On Linux with Rust 1.91 or later and Cargo, run these commands in a checkout.

```sh
./install.sh
buildlens doctor
```

The installer writes to `~/.local/bin` and the user configuration directory. It backs up previously managed files and leaves customized settings intact. Open a new Fish session to load the functions. In other shells, ensure `~/.local/bin` is on PATH and prefix a command with `buildlens`. Remove a user installation with `buildlens uninstall`.

## Use it

```sh
buildlens make -j8
buildlens --verbose make run
buildlens --raw make run
buildlens --errors-only cargo build
buildlens --format go build ./... > stages.log 2> diagnostics.log
buildlens --filter < build.log
buildlens --list-tools
```

Put BuildLens flags before the tool name. `--verbose` groups adjacent arguments by category with shell continuations, preserving their order. `--raw` bypasses formatting. `--filter` reads text without running commands from it. The summary goes to stderr. Use `buildlens status`, `buildlens config` and `buildlens doctor` for inspection.

In Fish, use `make run` as usual, `command make run` for one bypass, and `buildlens disable` or `buildlens enable` to toggle automatic formatting. Existing functions and abbreviations take precedence. Automatic wrappers pass through redirected output, pipelines, CI and nested Make invocations. For interactive debuggers, full-screen programs or byte-sensitive output, use `--raw`. A Makefile can hide the boundary between a build and a running program. Timings separate the two only when there is evidence of that transition.

## Coverage

The [inventory](integrations/tools.txt) contains **136 command names** in 0.3.0, including aliases, cross compilers and commands with explicit passthrough rules. Only installed commands are candidates for Fish wrappers. Recognition depends on the invocation. Typical examples include the following.

| Area | Examples |
| --- | --- |
| Native and cross compilation | GCC, Clang, LLVM, ARM, RISC-V, Rust, Go, Zig, Swift, Fortran, Ada, D, Pascal, Nim |
| Hardware, GPUs and WebAssembly | Verilator, Icarus Verilog, Yosys, GHDL, NVC, CUDA, HIP, GLSL, HLSL, Emscripten |
| JVM, .NET and functional languages | Java, Kotlin, Scala, Groovy, C#, F#, OCaml, Haskell, Erlang, Elixir |
| Web and scripting | TypeScript, Vue, Svelte, Vite, esbuild, Python bytecode, Ruby, Node.js and PHP syntax checks, Lua |
| Build systems and generators | Make, CMake, Ninja, Cargo, Meson, Bazel, Gradle, Maven, Protobuf, Bison, Flex, noninteractive TeX |

The test suite separates [synthetic parser cases](tests/fixtures/languages.simulated.txt) from [real compiler probes](tests/languages.py). BuildLens does not install compilers or guarantee that every version or option is recognized.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
python3 tests/languages.py
python3 tests/acceptance.py
```

Run the external tool tests on Linux. Missing optional tools are reported separately. See the [configuration example](config.example.toml), [architecture notes](docs/maintenance.md) and [promo sources](promo/README.md).
