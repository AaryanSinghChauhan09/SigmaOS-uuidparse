# SigmaOS-uuidparse

uuidparse(1)-compatible UUID field decoder: variant/type/timestamp extraction via libuuid uuid_time64 FFI, libsmartcols table/JSON/raw output, column selection, stdin tokenizer, permuting getopt_long replica (util-linux uuidparse port)

## Overview

`SigmaOS-uuidparse` — uuidparse(1)-compatible UUID field decoder: variant/type/timestamp extraction via libuuid uuid_time64 FFI, libsmartcols table/JSON/raw output, column selection, stdin tokenizer, permuting getopt_long replica (util-linux uuidparse port). It follows the fleet-wide
engineering principles: single responsibility, fail-fast errors, secure
defaults, AAA-tested code, and SigmaOS identity only.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
