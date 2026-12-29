# SigmaOS-uuidparse Component Wiki

uuidparse(1)-compatible UUID field decoder: variant/type/timestamp extraction via libuuid uuid_time64 FFI, libsmartcols table/JSON/raw output, column selection, stdin tokenizer, permuting getopt_long replica (util-linux uuidparse port)

## Overview

SigmaOS-uuidparse is a SigmaOS component. **Language:** rust · **Tier:** ? · **Stability:** stable

**Provides:** `sigmaos-uuidparse`, `uuidparse`, `uuid-info`

**Depends on:** (none)

**License:** GPL-3.0-or-later · **Maturity:** stable

**Test evidence:** cargo test

## Engineering principles

SigmaOS components follow fleet-wide rules: single responsibility,
fail-fast errors, secure defaults, SOLID/GRASP, DRY/KISS/YAGNI,
AAA + FIRST testing, SigmaOS identity only, GPL-3.0-or-later, and
`#![forbid(unsafe_code)]` outside kernel/driver modules.

## Development & verification

Run the build/test/lint gates before committing:

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

See `AGENTS.md` and `COMPONENT.toml` for the full contract and agent rules.

## Roadmap

**Next milestone:** Maintained

## See Also

- [Home](Home.md)
- [SigmaOS connector](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry and hub

---

*This page summarizes registry metadata; implementation details are established from the component repository's source, CI, and release evidence.*
