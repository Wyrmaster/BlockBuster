#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v cargo >/dev/null 2>&1; then
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
fi

cargo fmt --check
# clippy::cognitive_complexity is a nursery lint, so it has to be enabled explicitly; the threshold comes from
# clippy.toml. Its metric can differ from rust-code-analysis (used by bash tools/complexity.sh): clippy is a first filter,
# rca is authoritative for the final numbers. Both gates stay.
cargo clippy --all-targets -- -D warnings -W clippy::cognitive_complexity
cargo test
bash tools/complexity.sh
