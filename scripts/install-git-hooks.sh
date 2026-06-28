#!/usr/bin/env bash
set -euo pipefail

root="$(git rev-parse --show-toplevel)"
cd "$root"

git config core.hooksPath .githooks
chmod +x .githooks/pre-push

echo "Git hooks installed (.githooks/pre-push is active for this repo)."
