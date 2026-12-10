# Vendored crates

`vendor/` holds local copies of the eleven `rue-*` crates that make up the Rue compiler
frontend, wired in through `[patch.crates-io]` in the workspace manifest.

## Why

Rue is the high-level language accepted by [`compile_rue`](../crates/chik-sdk-types/src/load_clvk.rs),
and its LIR layer hands `DebugDialect` and `Allocator` values straight to the interpreter. The
published crates are compiled against the upstream `clvm`/`clvmr` packages, so those types are
distinct from the `clvk`/`clvkr` types used everywhere else in this SDK, and the two cannot be
mixed. Renaming the dependency is the only way to keep a single VM implementation in the graph.

## What changed

Nothing but the names. Each vendored crate is byte-identical to its published 0.12.0 counterpart
apart from these textual substitutions:

| Upstream | Vendored |
| --- | --- |
| `clvmr` | `clvkr` |
| `clvm-traits`, `clvm-utils`, `clvm-derive` | `clvk-traits`, `clvk-utils`, `clvk-derive` |
| `clvm`, `Clvm`, `CLVM` | `clvk`, `Clvk`, `CLVK` |
| `chia`, `Chia`, `CHIA` | `chik`, `Chik`, `CHIK` |

The crate names themselves (`rue-lir`, `rue-clvm`, …) are deliberately untouched, so the patch
entries keep matching, and `rue-clvm` still exports its library as `rue_clvm`.

## Maintenance

When bumping Rue, re-apply the substitutions rather than hand-editing the diff: copy the new
release out of the registry, run the same replacements, and confirm `cargo check -p chik-wallet-sdk`
still passes. Removing `vendor/` entirely would require upstream Rue to be published against
`clvkr`, which no release does today.
