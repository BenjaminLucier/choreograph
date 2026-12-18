# The oldest Rust the crate builds with, read from Cargo.toml like CI does.
msrv := `sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml`

# The query macros read `.sqlx/` instead of a database, as CI and `cargo publish` do, so a query
# changed without `just generate` fails here.
export SQLX_OFFLINE := "true"

# The database `generate` checks the queries against.
dev_db := "target/sqlx-dev.db"

# List the recipes.
default:
    @just --list

# Everything CI checks.
check: lint test web-dist
    cargo fmt --all --check
    cargo +{{msrv}} check --locked
    cargo +{{msrv}} check --locked --no-default-features
    cargo publish --dry-run --locked --allow-dirty
    cargo deny --locked check
    zizmor .github/workflows

# `.sqlx/`, the query data offline builds use, is made from a database made fresh from
# `migrations/`; needs `cargo install sqlx-cli --no-default-features --features sqlite`.

# Rewrite what is generated: `.sqlx/` and the console's types. Commit the result.
generate: types
    rm -f {{dev_db}} {{dev_db}}-shm {{dev_db}}-wal
    SQLX_OFFLINE=false DATABASE_URL=sqlite:{{dev_db}} cargo sqlx database create
    SQLX_OFFLINE=false DATABASE_URL=sqlite:{{dev_db}} cargo sqlx migrate run
    SQLX_OFFLINE=false DATABASE_URL=sqlite:{{dev_db}} cargo sqlx prepare -- --all-targets

# The test that compares `web/src/api/types.gen.ts` with the Rust types fails, and `check` with it,
# when this hasn't been run after a change.

# Rewrite the console's TypeScript types from the Rust types.
types:
    CHOREOGRAPHY_WRITE_TYPES=1 cargo test --locked --bin choreography web::types::

# Format the code.
fmt:
    cargo fmt --all
    pnpm --dir web exec biome check --write .

# Lint and type-check, with the console and without it.
lint: web-install
    cargo clippy --all-targets --locked -- -D warnings
    cargo clippy --all-targets --locked --no-default-features -- -D warnings
    cargo check --locked --no-default-features
    pnpm --dir web exec biome check .
    pnpm --dir web exec tsc -b

# Run every test, with the console and without it; a binary crate has no doc tests.
test: web-install
    cargo nextest run --locked --no-tests=pass
    cargo nextest run --locked --no-tests=pass --no-default-features
    pnpm --dir web test
    pnpm --dir web test:browser

# Install the console's packages, as the lockfile has them. Needs Node (`.node-version`) and pnpm.
web-install:
    pnpm --dir web install --frozen-lockfile

# Build the console into `web/dist`, which the binary embeds. Commit the result.
web: web-install
    pnpm --dir web build

# A debug build of the binary reads `web/dist` from disk: reload the page after each build.

# Rebuild the console on every change.
web-watch: web-install
    pnpm --dir web build:watch

# A fresh build into `target/`, compared with the files in `web/dist`.

# Fail if `web/dist` isn't what the console's source builds to.
web-dist: web-install
    rm -rf target/web-dist
    pnpm --dir web exec vite build --outDir ../target/web-dist --emptyOutDir
    diff -r web/dist target/web-dist
