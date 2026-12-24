# Changelog

All notable changes to this project will be documented in this file. 
The documentation is based on [Keep a changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- Scheduled daily `cargo-audit` security checks (12:00 UTC).
- `cargo-deny` workflow blocking disallowed licenses, wildcard versions, and unknown dependency sources.
- Rust build caching in CI workflows.

## [0.1.0] - 2026-11-26

### Added

- Initial Cargo workspace layout separating backend crates, shared contract, and Slint UI.
- GitHub Actions CI/CD pipeline for formatting, Clippy, tests, and cross-platform builds.
- Repository governance (`CODEOWNERS`, `.gitignore`, and license setup).
