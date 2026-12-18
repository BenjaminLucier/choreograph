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
check: lint test
    cargo fmt --all --check
    cargo +{{msrv}} check --locked
    cargo publish --dry-run --locked --allow-dirty
    cargo deny --locked check
    zizmor .github/workflows

# Rewrite `.sqlx/`, the query data offline builds use, from a database made fresh from `migrations/`.
# Needs `cargo install sqlx-cli --no-default-features --features sqlite`. Commit the result.
generate:
    rm -f {{dev_db}} {{dev_db}}-shm {{dev_db}}-wal
    SQLX_OFFLINE=false DATABASE_URL=sqlite:{{dev_db}} cargo sqlx database create
    SQLX_OFFLINE=false DATABASE_URL=sqlite:{{dev_db}} cargo sqlx migrate run
    SQLX_OFFLINE=false DATABASE_URL=sqlite:{{dev_db}} cargo sqlx prepare -- --all-targets

# Format the code.
fmt:
    cargo fmt --all

# Lint and type-check.
lint:
    cargo clippy --all-targets --locked -- -D warnings

# Run every test; a binary crate has no doc tests.
test:
    cargo nextest run --locked --no-tests=pass
