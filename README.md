# Canada Presence Calculator

[![Build Status](https://github.com/arnold-c/CanadaPresenceCalculator/actions/workflows/CI.yml/badge.svg?branch=main)](https://github.com/arnold-c/CanadaPresenceCalculator/actions/workflows/CI.yml?query=branch%3Amain)
[![Aqua](https://raw.githubusercontent.com/JuliaTesting/Aqua.jl/master/badge.svg)](https://github.com/JuliaTesting/Aqua.jl)

## CLI (`canada-presence-calculator`)

The CLI uses `canada-presence-calculator.toml` by default.

### Purpose

Canada Presence Calculator is a calendar-driven tracker for PR and
citizenship eligibility.
It is designed so you can maintain travel history in calendars, routinely
check status automatically, and export CSVs that make it easier to fill out the
official Government of Canada presence calculator instead of re-entering trips
every time.

### Download and run

Requirements: Rust (stable) and Cargo.

```bash
git clone https://github.com/arnold-c/CanadaPresenceCalculator.git
cd CanadaPresenceCalculator

# edit canada-presence-calculator.toml first (see configuration below)

# run from source
cargo run -- run
cargo run -- pr-check
cargo run -- citizenship-check --application-date 2027-01-01
cargo run -- csv --out out

# or build a binary
cargo build --release
./target/release/canada-presence-calculator run
```

The CLI loads `canada-presence-calculator.toml` from the repository root by default. Use
`--config path/to/file.toml` to point at a different file.

### Configuration (canada-presence-calculator.toml)

Required fields:
- `calendars.pr_url` and `calendars.visit_url` must be HTTPS URLs to iCal files.

Citizenship date behavior:
- `citizenship.application_date` can be omitted or left blank (`""`) to use
  today's local date at runtime.
- You can still override it with CLI flags like
  `--application-date 2027-01-01`.

Optional fields:
- `calendars.absence_url` for an absence calendar.
- `options.acceptable_timezones`, `options.timezone_strict`, and
  `options.planning_mode` to control parsing and future events.
- `outputs.csv_dir` and `outputs.format` for output settings.

Example:

```toml
[calendars]
pr_url = "https://example.com/pr-calendar.ics"
visit_url = "https://example.com/visit-calendar.ics"
absence_url = "https://example.com/absence-calendar.ics"

[options]
acceptable_timezones = [
  "America/New_York",
  "America/Toronto",
  "America/Vancouver",
  "America/Edmonton",
]
planning_mode = false
timezone_strict = true
filter_to_present = false

[pr]
min_required_days = 730
requirement_period_days = 1825

[citizenship]
min_required_days = 1095
requirement_period_days = 1825
max_temp_days = 365
application_date = "2027-01-01"

[outputs]
csv_dir = "out"
format = "text"
```

### Calendar entry formats

You will typically keep three calendars. All timestamps must be datetimes
(not VALUE=DATE) and use a timezone from `acceptable_timezones`.

1) PR calendar (post-PR presence in Canada)
- `DTSTART`: entry datetime into Canada
- `DTEND`: exit datetime from Canada
- `SUMMARY`: `ENTRY\;EXIT` (ports), for example `YYZ\;YVR`
- `DESCRIPTION`: optional notes

2) Visit calendar (pre-PR temporary presence)
- Same structure as the PR calendar, but used only for pre-PR time.

3) Absence calendar (optional, time outside Canada)
- `DTSTART`: exit datetime from Canada
- `DTEND`: re-entry datetime to Canada
- `SUMMARY`: destination country (e.g., `United States`)
- `DESCRIPTION`: reason for travel (free text)

### How days are calculated

Rules in this tool are based on the code in `src` and aligned with the
Government of Canada presence calculator FAQ:
https://eservices.cic.gc.ca/rescalc/redir.do?redir=faq

- Presence entries are expanded into daily presence and counted inclusive of
  entry and exit dates.
- Absences are counted only as full days outside Canada, strictly between
  exit and re-entry dates (exit/entry days are not counted as absences).
- PR check uses a rolling window (`pr.requirement_period_days`) and counts
  days present from post-PR events, minus absences.
- Citizenship check uses a rolling window ending on the day before the
  application date (or the most recent trip end date when not in planning
  mode).
- Pre-PR days count at 0.5, capped by `citizenship.max_temp_days`.
- Post-PR days for citizenship are counted as the full period from PR start
  through the effective end date, minus absence days.

### CSV outputs

The CLI writes CSVs you can review or use to populate the official calculator:

- `time-in-canada.csv` (from `csv` command, PR events only)
- `time-in-canada-all.csv`
- `time-in-canada-pr-rolling.csv`
- `time-in-canada-citizenship-rolling.csv`
- `absences-all.csv`
- `absences-citizenship-rolling.csv`
