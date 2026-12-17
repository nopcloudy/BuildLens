# Contributing

Keep the original argument order and preserve unknown output byte for byte. Reuse the existing stage and diagnostic events. Never execute a command found in a log.

1. Add a compiler to `src/parser/toolchains.rs` and, for automatic use, to `integrations/tools.txt`. Reserve interactive, runtime and machine-readable commands for passthrough.
2. Add positive examples to `tests/fixtures/languages.simulated.txt` and negative cases to `tests/languages.rs`. Mark synthetic logs clearly. Do not commit private paths or proprietary source.
3. Add a real isolated example to `tests/languages.py` when possible. It must compare direct and wrapped behavior and skip a missing tool explicitly.
4. Run the checks in the README. Use a small PR describing the command, expected output, preservation guarantees, and which compiler versions you tested.

## Reporting a regression

Include the BuildLens version, shell, terminal, compiler version and a minimal reproducer. Compare with `command make` or `buildlens --raw ...`. Scrub paths, environment variables, tokens and unpublished source before sharing logs. Do not post security-sensitive material to a public issue.
