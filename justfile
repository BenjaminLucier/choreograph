# List the recipes.
default:
    @just --list

# Everything CI checks.
check: lint test
    cargo fmt --all --check
    cargo publish --dry-run --locked --allow-dirty
    cargo deny --locked check
    zizmor .github/workflows

# Format the code.
fmt:
    cargo fmt --all

# Lint and type-check.
lint:
    cargo clippy --all-targets --locked -- -D warnings

# Run every test; a binary crate has no doc tests.
test:
    cargo nextest run --locked --no-tests=pass
