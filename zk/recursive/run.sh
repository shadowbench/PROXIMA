#!/bin/sh
# Plonky2 uses nightly-only Rust features; RUSTC_BOOTSTRAP=1 enables them on a stable toolchain.
RUSTC_BOOTSTRAP=1 cargo run --release --bin history "$@"
