# SigmaOS-uuidparse

uuidparse(1)-compatible UUID field decoder with table/JSON/raw output

**Status:** stable · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-uuidparse`, `uuidparse`, `uuid-info`
- **Depends on:** none declared

## Overview

`uuidparse(1)`-compatible UUID decoder for SigmaOS.

Faithful Rust port of util-linux 2.41.3 `misc-utils/uuidparse.c`:

- UUID field decoding via libuuid FFI (`uuid_parse`, `uuid_variant`,
  `uuid_type`, **`uuid_time64`** — the 64-bit-time ABI the C tool links
  on this platform, not the legacy 32-bit `uuid_time` wrapper).
- Table/JSON/raw rendering via libsmartcols `dlopen` FFI — column
  geometry, headings, and JSON (`"uuids"` document) match by
  construction.
- `string_add_to_idarray` column selection with `+`/`-` prefixes and
  the exact "unknown column prints to end of list" warnx behavior.
- Faithful `scanf(" %36[^ \t\n]%*c")` stdin tokenizer, including the
  quirk that a token ending exactly at EOF is discarded (`!feof`).
- Permuting `getopt_long` replica with `{J,r}` mutual exclusion
  (no Try-line, matching `err_exclusive_options`).
- `strtimeval_iso(ISO_TIMESTAMP_COMMA)` port for time-based UUIDs.
- libc-stdio output with `close_stdout` write-error parity.

## Verification

Differential-tested byte-identical (stdout + stderr + rc) against
util-linux 2.41.3 `uuidparse` across ~80 invocations: all UUID variants
(v1/v3/v4/v5/v6/v7, nil, invalid), every output mode, column selection
edge cases, stdin tokenization, and `/dev/full`.

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-uuidparse)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
