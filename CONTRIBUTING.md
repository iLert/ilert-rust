# Contributing to ilert-rust

Thank you for helping improve ilert-rust. This guide explains how to report problems, propose changes and get a pull request merged.

Everyone taking part is expected to follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## Questions and support

For questions about your ilert account or the ilert platform, contact [ilert support](https://docs.ilert.com/knowledge-base/contact). GitHub issues are for bugs and feature requests in this repository.

## Reporting bugs and requesting features

[Open an issue](https://github.com/iLert/ilert-rust/issues/new/choose) and pick the bug report or feature request template. A good bug report names the crate and Rust versions and includes a minimal code snippet and the error output, with keys removed.

Do not report security vulnerabilities in issues. Follow the [security policy](SECURITY.md) instead.

## Development

### Prerequisites

- Rust stable, installed with [rustup](https://rustup.rs), with the `clippy` and `rustfmt` components
- Rust 1.88, the oldest version CI tests (`rustup toolchain install 1.88`)

### Build, test and lint

These are the checks CI runs on every pull request:

```sh
cargo build --locked --all-targets
cargo test --locked
cargo +1.88 test --locked                            # the oldest Rust version CI tests
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo audit --deny warnings                          # needs cargo-audit: cargo install cargo-audit
cargo package --locked                               # builds the crate from its packaged sources
```

The integration tests in `tests/integration.rs` run against a local mock server ([wiremock](https://crates.io/crates/wiremock)) and need no ilert account. To try the client against your account, run the example. It opens a real alert, so use an alert source whose escalation policy notifies no one:

```sh
ILERT_API_TOKEN=... ILERT_INTEGRATION_KEY=... cargo run --example quickstart
```

### Project layout

| Path | Contents |
| --- | --- |
| `src/lib.rs` | Crate documentation and modules |
| `src/ilert.rs` | The client: configuration, authentication, starting requests |
| `src/ilert_builders.rs` | Request builders, and one trait per API resource and HTTP method |
| `src/ilert_error.rs` | The error type |
| `tests/integration.rs` | Integration tests against a mock server |
| `examples/` | Runnable examples |

## Pull requests

1. Fork the repository and create a branch from `master`.
2. Keep each pull request to one topic. Add or update tests for behavior changes, document new public items, and add an entry to `CHANGELOG.md` for user-visible changes.
3. Changes to public types, traits or method signatures are breaking changes under [semantic versioning](https://semver.org); call them out in the pull request.
4. Write commit subjects in the imperative mood with a [Conventional Commits](https://www.conventionalcommits.org) type, for example `fix: handle empty response bodies`.
5. Make sure the checks above pass, then open the pull request and fill in the template.

A maintainer reviews every pull request and merges it only after CI has passed.

## Releases

Maintainers set the new version in `Cargo.toml`, run `cargo update --workspace` so that `Cargo.lock` records it too (CI builds with `--locked`), add the dated `CHANGELOG.md` entry, merge to `master` and push the tag `v<version>`, for example `v5.2.1`, on the merged commit, one tag per push (GitHub starts no workflow for tags when more than three are pushed at once). Earlier releases were tagged without the `v`, where they were tagged at all.

The release workflow checks that the tag matches `Cargo.toml` and is on `master`, runs CI, publishes the crate to crates.io with [trusted publishing](https://crates.io/docs/trusted-publishing) and creates the GitHub release. It marks the release as GitHub's latest release only if its tag is the highest `vX.Y.Z` tag in the repository. A tag counts whether or not its release succeeded: delete the tag of a release that failed and will not be retried, or lower releases after it are not marked as latest. To stop a release, cancel its run before you delete the tag: a run whose tag was deleted still publishes.

If the crate was published but creating the GitHub release failed, use **Re-run failed jobs**, which runs only the GitHub release job again. A re-run of the publish job fails, because crates.io does not accept a version twice. GitHub allows re-runs for 30 days after the run; after that, create the GitHub release with `gh release create v<version> --verify-tag --generate-notes --title v<version>`, adding `--latest=false` unless it is the highest release.

## License

ilert-rust is dual-licensed under the [MIT License](LICENSE-MIT) and the [Apache License 2.0](LICENSE-APACHE). Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in ilert-rust by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
