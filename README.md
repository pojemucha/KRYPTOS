# KRYPTOS

A peer-to-peer, post-quantum, censorship-resistant messenger built in Rust and Slint.

## Architecture
- `crates/app` — Binary entrypoint wiring core and UI
- `crates/contract` — Shared `UiCommand` and `CoreEvent` types
- `crates/core` — Application orchestrator
- `crates/crypto` — PQXDH, Double Ratchet, and Sealed Sender
- `crates/net` — Multi-transport router (LAN, Arti/Tor, Nym) and blinded DHT
- `crates/storage` — Local SQLCipher database
- `crates/ui` — Slint desktop frontend

## Development & Tests
```bash
cargo fmt --all -- --check
```
```bash
cargo clippy --workspace --all-targets -- -D warnings
```
```bash
cargo test --workspace
```

## Documentation
- [TESTS.md](TESTS.md) — описание всех 20 тестов: 10 обычных (unit) и 10 с мок-объектами (`MockTrustedStore`, `MockEventSink`, `MockTransport`).
- [IDEF0.md](IDEF0.md) — контекстная диаграмма IDEF0 (A-0): система как «чёрный ящик» с описанием входов, выходов, управления и механизмов (ICOM).
