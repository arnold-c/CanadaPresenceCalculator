# PRChecker

[![Build Status](https://github.com/arnold-c/PRChecker.jl/actions/workflows/CI.yml/badge.svg?branch=main)](https://github.com/arnold-c/PRChecker.jl/actions/workflows/CI.yml?query=branch%3Amain)
[![Aqua](https://raw.githubusercontent.com/JuliaTesting/Aqua.jl/master/badge.svg)](https://github.com/JuliaTesting/Aqua.jl)

## Rust CLI (prchecker)

The Rust CLI lives in `prchecker-cli` and uses `prchecker.toml` by default.

Example commands:

```bash
cd prchecker-cli
cargo run -- run
cargo run -- pr-check
cargo run -- citizenship-check --application-date 2027-01-01
cargo run -- csv --out out
```
