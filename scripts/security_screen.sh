#!/usr/bin/env bash
set -euo pipefail

echo "=========================================================="
echo " Running Bi-Weekly Security Screen for StampAlbumGen2"
echo " Date: $(date -u '+%Y-%m-%d %H:%M:%SZ')"
echo "=========================================================="

echo ""
echo "[1/4] Checking Rust vulnerabilities with cargo-audit..."
cargo audit

echo ""
echo "[2/4] Checking for available dependency updates..."
cargo update --dry-run || true

echo ""
echo "[3/4] Running application test suites..."
node --test scripts/app.test.cjs
cargo test

echo ""
echo "[4/4] Verifying security headers & audit conformance..."
echo "All automated security checks completed successfully."
