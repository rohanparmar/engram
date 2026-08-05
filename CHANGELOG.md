# Changelog

All notable changes to Engram will be documented in this file. The format is
based on Keep a Changelog, and public release identifiers follow Semantic
Versioning.

## [Unreleased]

### Added

- Build identity metadata covering the Engram release, exact Git commit and
  dirty state, build timestamp, draft EMP compatibility, database schema, and
  active model and policy versions.
- `engram version --json` plus shared Rust and Python version APIs.
- Fail-closed protocol-major compatibility checks and version-bearing local
  placeholder health receipts.

`0.1.0-dev.0` is a development identifier, not a published release. The
bootstrap `engram.v1` protocol remains `DRAFT_NOT_RELEASED`; M12-001 owns the
first stable EMP release and compatibility baseline.
