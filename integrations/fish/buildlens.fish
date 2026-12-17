# Managed by BuildLens. User functions take precedence.
status is-interactive; or return
set -q CI; and return
set -q BUILDLENS_ACTIVE; and return
set -q MAKELEVEL; and return
test -x "$HOME/.local/bin/buildlens"; or return
contains -- "$HOME/.local/bin" $PATH; or set -gx PATH "$HOME/.local/bin" $PATH

# Same-name functions retain Fish's native command completions. No eval or aliases.
begin
    set -l tool
    for tool in make gmake gcc g++ cc c++ clang clang++ verilator iverilog vvp ld ar objcopy objdump cmake ninja cargo rustc yosys sbt mill riscv64-linux-gnu-gcc riscv64-linux-gnu-g++ riscv64-unknown-elf-gcc riscv64-unknown-elf-g++
        command -sq -- "$tool"; or continue
        functions -q -- "$tool"; and continue
        abbr -q -- "$tool"; and continue
        function $tool --inherit-variable tool --description 'BuildLens interactive wrapper'
            if not isatty stdin; or not isatty stdout; or not isatty stderr; or status is-command-substitution; or set -q CI; or set -q BUILDLENS_ACTIVE; or set -q MAKELEVEL; or not test -x "$HOME/.local/bin/buildlens"
                command "$tool" $argv
            else
                command "$HOME/.local/bin/buildlens" --auto -- "$tool" $argv
            end
        end
    end
end
