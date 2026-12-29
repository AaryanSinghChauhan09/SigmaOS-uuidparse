# STATUS — SigmaOS-SigmaOS-uuidparse

- **State:** implemented, oracle-verified, published.
- **Fidelity:** byte-identical vs util-linux 2.41.3 `uuidparse(1)`
  (stdout/stderr/rc) across the differential suite incl. stdin and
  `/dev/full` paths.
- **Tests:** lib unit tests (uuid_time64, variant/type, ISO format,
  scanf tokenizer) + CLI integration tests. clippy `-D warnings` and
  fmt clean.
- **Notable:** uses `uuid_time64` (UUID_2.40) — the legacy `uuid_time`
  symbol writes a 32-bit `timeval` and produces garbage here.
