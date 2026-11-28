#!/usr/bin/env sh
# SPDX-License-Identifier: BSD-2-Clause
# Copyright jdknight

set -e

cargo fmt

cargo clippy --locked --all-targets -- -D warnings

cargo test --locked

cargo publish --dry-run --allow-dirty

echo ""
echo "Package files:"
cargo package --list --allow-dirty
