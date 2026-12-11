# chik-rue

Six crates from the [Rue](https://github.com/xch-dev/rue) compiler frontend, republished under the
`chik-rue-*` names so they can depend on `clvk` instead of the upstream `clvm` packages.

## Why these crates exist

`chik-sdk-types` compiles `.rue` sources through Rue and passes LIR values straight to the
interpreter, so `DebugDialect` and `Allocator` cross a crate boundary. Rust identifies types by
crate rather than by shape, so a graph holding both `clvmr` and `clvkr` produces two unrelated
`Allocator` types and `run_program` rejects the dialect Rue supplies.

The previous workaround was a `[patch.crates-io]` shim in the workspace root. That works for local
builds but not for `cargo publish`: the verification build of a package has no access to the
workspace patch table, so the published crate failed to compile. Republishing the affected crates
removes the need for any patch, for this workspace and for consumers.

## What was forked

The closure is every Rue crate that reaches the VM, directly or through another Rue crate:

| Fork | Replaces | Depends on the VM |
| --- | --- | --- |
| `chik-rue-clvk` | `rue-clvm` | yes |
| `chik-rue-types` | `rue-types` | yes |
| `chik-rue-lir` | `rue-lir` | yes |
| `chik-rue-hir` | `rue-hir` | via `chik-rue-lir` |
| `chik-rue-lint` | `rue-lint` | via `chik-rue-hir` |
| `chik-rue-compiler` | `rue-compiler` | yes |

`rue-ast`, `rue-parser`, `rue-lexer`, `rue-diagnostic` and `rue-options` stay on crates.io: they
never touch VM types, so forking them would add maintenance for nothing.

## What changed

Only names. The logic is byte-identical to Rue 0.12.0.

- Dependency and crate names: `clvmr` → `clvkr`, `clvm-traits` → `clvk-traits`, `clvm-utils` →
  `clvk-utils`, and the intra-Rue references now point at the forks above.
- VM-facing identifiers: `ToClvm` → `ToClvk`, `FromClvm` → `FromClvk`, `clvm_list` → `clvk_list`,
  `ChiaDialect` → `ChikDialect`, `ClvmFlags` → `ClvkFlags`, `ClvmOp` → `ClvkOp`, and so on.
- Package metadata: names, repository and keywords.

One name intentionally stays upstream: `DiagnosticKind::InvalidExternalClvm` is defined by
`rue-diagnostic`, which is not forked, so both sides must keep spelling it the same way.

Upstream test, bench and example targets are dropped, so these crates contribute only their
libraries to this workspace.

## Maintenance

When Rue publishes a new version, re-copy the six crates and re-apply the substitutions rather than
merging a hand-edited diff. Keep the fork set to the closure above: adding a crate that does not
reach the VM buys nothing, and dropping one breaks the build at the first VM type that crosses the
boundary.
