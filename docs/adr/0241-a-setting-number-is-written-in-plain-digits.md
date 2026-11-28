# ADR-0241: A setting's number is written in plain digits

## Context

`platform::config` loads every setting once at startup into typed values, so a misconfiguration fails at startup (OPS-01). The settings that are whole numbers were parsed with the integer parser of Rust's standard library, which takes `+600` and `007`. The reference deployment's own check of a setting that it reads as a number, `whole_number` in `deploy/tasks/common.sh`, refuses both, since a shell's arithmetic reads a leading zero as octal, so one text could name two numbers.

The alternative was to keep taking every text that Rust's parser of a number takes.

## Decision

Each number that OPS-01 lists is written in digits alone, with no sign and no leading zero, and is range-checked, so `+600` and `007` fail startup, while a lone `0` is a number. `whole_number` in `numbers.rs` reads each of them, and OPS-01's test refuses a line of the sources of `platform::config` and of `encryption.rs` that parses an integer elsewhere.

## Consequences

- A setting's number has the same written form for the API as for the reference deployment's checks.
- An operator who writes a number with a sign or a leading zero fails startup, as with any other malformed setting (OPS-03), rather than starting on what the parser made of it.
- A new reader of a number in `platform::config` goes through `whole_number`, which OPS-01's test of the sources and its review hold it to.

## Status

Accepted.
