# The `clvmr` compatibility shim

`vendor/clvmr-shim` is a twenty line crate that re-exports `clvkr` under the upstream `clvmr`
name, wired in through `[patch.crates-io]` in the workspace manifest.

## Why it exists

The Rue compiler frontend (`rue-lir`, `rue-compiler`, `rue-clvm`, `rue-types`, plus the rest of the
`rue-*` family) is published against the upstream `clvm`/`clvmr` packages. Rue hands LIR values to
the interpreter directly, so `DebugDialect` and `Allocator` cross the crate boundary.

Rust identifies types by crate, not by shape. With both `clvmr` and `clvkr` in the graph there are
two unrelated `Allocator` types, and `run_program` rejects the dialect that Rue supplies:

```
error[E0308]: mismatched types
  = note: `clvkr::Allocator` and `clvmr::allocator::Allocator` have similar names,
          but are actually distinct types
```

Pointing the `clvmr` package name at this shim collapses both names onto one implementation, so no
crate has to be forked or vendored.

## What it re-exports

`pub use clvkr::*;` covers the API surface, since `clvkr` is a rename of `clvmr` at the same
version. Two aliases bridge the items the Chik fork renamed:

| Upstream name | Provided by |
| --- | --- |
| `clvmr::ChiaDialect` | `clvkr::ChikDialect` |
| `clvmr::ClvmFlags` | `clvkr::ClvkFlags` |

Any further renames in `clvkr` need a matching alias here; the compiler flags them as unresolved
imports inside `rue-*`, which is the signal to extend this file.

## Consumers

`[patch]` is only honoured in the root workspace, so a crate that depends on this SDK has to
declare the same single line:

```toml
[patch.crates-io]
clvmr = { path = "../chik-wallet-sdk/vendor/clvmr-shim" }
```
