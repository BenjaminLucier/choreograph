# Contributing

Thanks for helping out! Bug reports, ideas and pull requests are welcome.

## Before you start

- **Bugs and small fixes:** a PR is welcome, ideally with a failing test.
- **Features and larger changes:** please open an issue first so we can agree
  on the approach before you spend time on it. New dependencies need a reason.
- Keep PRs small and focused, and justify every new dependency.
- By taking part you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Building

You need Rust 1.94 or newer. Tests use [`cargo-nextest`](https://nexte.st/),
and the checks also use `cargo-deny` and `zizmor`.

```sh
cargo run
```

## Queries

SQL is written only as literals in sqlx's `query!` macros, which are checked at build time against
`.sqlx/`, committed query data, so builds need no database. After changing a query or a migration,
run `just generate` (needs `cargo install sqlx-cli --no-default-features --features sqlite`) and
commit `.sqlx/` with the change.

## Checks

CI runs the following, and all must pass. `just check` runs all of it:

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo nextest run --locked --no-tests=pass
cargo check --locked    # on the Rust version in Cargo.toml
cargo publish --dry-run --locked
cargo deny --locked check
```

Tests run on Linux, macOS and Windows. A workflow audit
([zizmor](https://docs.zizmor.sh/)) checks `.github/workflows/`.

## Tests

- Tests that need the whole program live in `tests/` and run the real binary; inline unit tests
  cover pure logic.
- Behaviour changes need a test in the same PR.

## Commit messages and PR titles

Commits follow [Conventional Commits](https://www.conventionalcommits.org/),
since the changelog is generated from them: `feat:` for new behaviour, `fix:`
for bugs, and `docs`, `refactor`, `test`, `perf`, `ci` or `chore` for the
rest. Scope it with the module it touches, as in `feat(config): add a
listen address`. Mark breaking changes with `!`, as in `feat!: ...`.

PRs are squash-merged, so the **PR title** becomes the commit message, and CI
checks that it is a Conventional Commit.

## Releases

[release-plz](https://release-plz.dev/) keeps a release PR open that bumps
the version and adds the `CHANGELOG.md` entries generated from `feat`, `fix`
and `perf` commits. Merging it publishes to crates.io through trusted
publishing (no stored token), tags `vX.Y.Z` and creates the GitHub release.
The first version is published by hand before trusted publishing can be set up.

## Who decides

This project is maintained by one person, who reviews every change and makes
the final call on direction. That's a matter of scale, not a closed door: if
you contribute regularly and want a bigger role, such as reviewing, owning a
part of the code or helping steer it, say so in an issue. This section will
change as the project gains maintainers.

## License

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this project by you shall be licensed under the
project's license (`MIT OR Apache-2.0`), as defined in the Apache-2.0
license, without any additional terms or conditions.
There is no CLA and no sign-off requirement.
