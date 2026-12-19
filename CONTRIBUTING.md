# Contributing

Contributions to cascette-rs are welcome. See `AGENTS.md` for repository
conventions and `docs/src/development/` for setup and testing details.

## Development Setup

Requirements: Rust 1.98, `protoc`, and the tools listed in `.mise.toml`.
Install them with `mise install`. See [Project Setup](docs/src/development/setup.md)
for details.

## Quality Gates

Run these checks before committing. CI uses the same flags and treats warnings
as errors:

```bash
cargo fmt --all -- --check
RUSTFLAGS="-D warnings" cargo check --workspace --all-targets
RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets
RUSTFLAGS="-D warnings" cargo nextest run --profile ci --workspace
RUSTFLAGS="-D warnings" cargo nextest run --profile ci --no-default-features --workspace
RUSTFLAGS="-D warnings" cargo nextest run --profile ci --all-features --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo deny check
RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown \
  -p cascette-crypto -p cascette-formats -p cascette-cache -p cascette-protocol
```

Changes to `.github/workflows/` must also pass `arbitre`.

## Pull Requests

- Keep each pull request focused on one change.
- Add tests for new behavior and bug fixes. Binary format changes need
  round-trip tests. Parser changes should cover truncated and malformed input.
- Update `docs/src/` when a public API changes. Update the crate `README.md`
  when capabilities, flags, or limitations change.
- Add an entry under `## [Unreleased]` in `CHANGELOG.md`.
- Do not include unrelated formatting or refactoring changes.
- CI must pass before merge.

## Commit Messages

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/)
with a scope, for example:

```text
fix(cache): reject empty CDN range requests
docs(agent): correct CLI flag names
feat(formats): add size manifest builder
```

Write factual, short commit messages. State what changed and why. Do not
describe plans as completed work.

## Release Process

1. Update `[workspace.package] version` in `Cargo.toml`.
2. Move `## [Unreleased]` entries in `CHANGELOG.md` to the new version section
   with the release date.
3. Run the quality gates.
4. Commit the release preparation and create a signed or annotated tag
   `vX.Y.Z`.
5. Push the tag. `.github/workflows/release.yml` creates a draft GitHub release
   and uploads `cascette-ribbit` and `cascette-agent` archives for Linux
   (x86_64), macOS (aarch64), and Windows (x86_64).
6. Review the draft release notes, add missing notes, and publish the release.

Workspace crates are versioned together. Publishing to crates.io is manual.
