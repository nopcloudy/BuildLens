# Managed by BuildLens. User functions take precedence.
status is-interactive; or return
set -q CI; and return
set -q BUILDLENS_ACTIVE; and return
set -q MAKELEVEL; and return
if test -x "$HOME/.local/bin/buildlens"
    contains -- "$HOME/.local/bin" $PATH; or set -gx PATH "$HOME/.local/bin" $PATH
end
command -sq buildlens; or return

# Same-name functions retain Fish's native command completions. No eval or aliases.
begin
    set -l tool
    for tool in (command buildlens --list-tools)
        command -sq -- "$tool"; or continue
        functions -q -- "$tool"; and continue
        abbr -q -- "$tool"; and continue
        function $tool --inherit-variable tool --description 'BuildLens interactive wrapper'
            if not isatty stdin; or not isatty stdout; or not isatty stderr; or status is-command-substitution; or set -q CI; or set -q BUILDLENS_ACTIVE; or set -q MAKELEVEL; or not command -sq buildlens
                command "$tool" $argv
            else
                command buildlens --auto -- "$tool" $argv
            end
        end
    end
end
