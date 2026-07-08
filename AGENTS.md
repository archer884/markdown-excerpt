# AGENTS.md

Notes for AI agents and contributors working on this repository.

## Project overview

`mx` is a small Rust CLI that extracts the content under one or more headings
from a markdown file. Source lives entirely in `src/main.rs`; there is no
library crate, no integration test crate, and no examples.

## Build, run, lint

- Build: `cargo build`
- Run: `cargo run -- <file> -s "Heading"` (or `cargo run --release ...` for an
  optimised binary at `target/release/mx`)
- Lint: `cargo clippy -- -D warnings`
- Format: `cargo fmt`
- No test target is configured. If you add tests, use `#[cfg(test)]` modules
  in `src/main.rs` and run them with `cargo test`.

## Layout

- `Cargo.toml` — package name `mx`, single dependency `clap` (derive,
  `wrap_help`).
- `src/main.rs` — entire program. Entry point at `main` (`src/main.rs:19`),
  CLI parsing via the `Opts` struct (`src/main.rs:5`), section parsing in
  `parse_sections` (`src/main.rs:52`), heading detection in `parse_heading`
  (`src/main.rs:81`).
- `Cargo.lock` — checked in.
- `.gitignore` — ignores `/target`.

## CLI surface

Defined by `Opts` in `src/main.rs:5`. The heading flag is `-s` / `--section`
(not `-h`, which is reserved by clap for help). Multiple values may be passed
either by repeating the flag or by comma-separating: `-s "A","B"` and
`-s "A" -s "B"` are equivalent. `clap` is built with the `wrap_help` feature
so long help text wraps in narrow terminals.

## Section model

Implemented in `parse_sections` (`src/main.rs:52`). The parser is two-pass:

1. Scan all lines and collect every ATX heading (1–6 leading `#`s followed by
   whitespace, see `parse_heading` at `src/main.rs:81`) along with its line
   index and level.
2. For each heading, the section ends at the next heading whose level is less
   than or equal to the current one. A section's `content` therefore contains
   the heading itself plus every nested sub-section.

This means asking for a chapter returns the chapter *and* its sub-sections, and
asking for a sub-heading returns just that sub-heading. Duplicate titles all
match, in file order, separated by a blank line on output.

## Code conventions

- No comments in source. Match the existing terse style.
- Prefer returning `io::Result<()>` from helpers and bubbling errors to
  `main`, which prints `{e}` to stderr and exits 1 (`src/main.rs:20`).
- Use `clap` derive macros; do not pull in `clap_builder` directly.
- Heading detection only handles ATX style (`#` … `######`). Setext
  underlines are not parsed. Don't add support without a clear need.
- Matching is case-sensitive and trims the heading text from the file, but
  not the user's CLI input. Be deliberate before changing that.

## Known gaps

- `run` is not exercised by tests. It currently does file I/O and writes to
  stdout/stderr, so a test would need a temp file plus output capture; the
  parse functions (`parse_sections`, `parse_heading`) are tested instead.
  Add a `run` test if behaviour beyond parsing (e.g. blank-line separator,
  missing-heading warning) starts changing.
