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

### Absence calendar (optional)

Absence events represent time outside Canada and are counted as full days
strictly between the exit and re-entry dates. Use an additional calendar with:

- `SUMMARY`: destination country (e.g., `United States`)
- `DESCRIPTION`: reason for travel (free text)
- `DTSTART`: exit datetime
- `DTEND`: re-entry datetime

When configured, the CLI writes `absences-all.csv` and
`absences-citizenship-rolling.csv` alongside the other CSV exports.
