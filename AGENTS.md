# AGENTS.md

Notes for AI agents and contributors working on this repository.

## Project overview

`mx` is a small Rust CLI that extracts the content under one or more headings
from a markdown file. Source lives in `src/main.rs` (CLI + parsing) and
`src/mcp.rs` (the MCP server); there is no library crate, no integration test
crate, and no examples.

## Build, run, lint

- Build: `cargo build`
- Run: `cargo run -- <file> -s "Heading"` (or `cargo run --release ...` for an
  optimised binary at `target/release/mx`)
- Lint: `cargo clippy -- -D warnings`
- Format: `cargo fmt`
- No test target is configured. If you add tests, use `#[cfg(test)]` modules
  in `src/main.rs` and run them with `cargo test`.

## Layout

- `Cargo.toml` — package name `mx`, dependencies `clap` (derive, `wrap_help`)
  and `serde_json` (used only by the MCP server).
- `src/main.rs` — CLI. Entry point at `main`, CLI parsing via the `Opts`
  struct, extraction in `excerpt` (shared with the MCP server), section
  parsing in `parse_sections`, heading detection in `parse_heading`,
  compact structure JSON in `metadata`.
- `src/mcp.rs` — the `mx --mcp` server. A hand-rolled JSON-RPC 2.0 / stdio
  MCP implementation (no SDK dependency). Reuses `crate::excerpt`,
  `crate::parse_sections`, and `crate::metadata` from `main.rs`.
- `Cargo.lock` — checked in.
- `.gitignore` — ignores `/target`.

## CLI surface

Defined by `Opts` in `src/main.rs:5`. The heading flag is `-s` / `--section`
(not `-h`, which is reserved by clap for help). Multiple values may be passed
either by repeating the flag or by comma-separating: `-s "A","B"` and
`-s "A" -s "B"` are equivalent. `clap` is built with the `wrap_help` feature
so long help text wraps in narrow terminals. `-i` / `--index` selects a
zero-based scene within each requested section (see the scene model below).
`--index` requires exactly one `-s` (enforced in `run` and in the MCP
`excerpt` handler; extracting a scene from several sections is rejected).
`--mcp` runs the MCP server instead of extracting, and `--mcp-config` prints a
ready-to-paste `mcpServers` block (via `print_mcp_config`, using
`std::env::current_exe()`) and exits. Both `--mcp` and `--mcp-config` conflict
with `file`/`-s`/`-i`, and `file` is optional when either is present
(`required_unless_present_any`).

## MCP server

Lives in `src/mcp.rs`, entered via `mx --mcp` (dispatched at the top of `run`).
It is a minimal hand-rolled JSON-RPC 2.0 server over stdio: one JSON message
per line, requests answered by id, notifications (`notifications/*`, no id)
answered with silence. Handled methods: `initialize`, `tools/list`,
`tools/call`, `ping`. Four tools are exposed — `excerpt` (mirrors the CLI:
`sections` array plus `file`/`content`, plus an optional `index`),
`list_headings`, `scenes` (splits one `section` on `<br>` lines and returns
the scenes as one content block each, via `multi_text_result`), and
`metadata` (compact JSON structure: omit `section` for a document outline of
`level`/`title`/`scene_count` per heading; pass `section` for per-scene
`chars`/`lines`; pass `section`+`index` for one scene — no content previews).
Tool-level problems (bad args, file read failure, nothing matched) come back
as a normal result with `isError: true`, not a JSON-RPC error; only unknown
methods use a JSON-RPC error. Keep stdout for protocol messages only — never
log to it. `PROTOCOL_VERSION` is the fallback echoed when a client sends no
version.

## Section model

Implemented in `parse_sections` (`src/main.rs:52`). The parser is two-pass:

1. Scan all lines and collect every ATX heading (1–6 leading `#`s followed by
   whitespace, see `parse_heading` at `src/main.rs:81`) along with its line
   index and level.
2. For each heading, the section ends at the next heading whose level is less
   than or equal to the current one. A section's `content` therefore contains
   the heading itself plus every nested sub-section.

This means asking for a chapter returns the chapter *and* its sub-sections, and
asking for a sub-heading returns just that sub-heading. `parse_sections` still
returns every heading (duplicates included), but `excerpt` (`src/main.rs`)
emits only the *first* matching section per requested title; multiple requested
headings are separated by a blank line on output.

## Scene model

`split_scenes` (`src/main.rs`) divides a section's `content` on lines that are
*solely* a break tag — `is_break_line` compacts a line (strips all whitespace,
lowercases) and matches `<br>` or `<br/>`, so `<br>`, `<br/>`, and `<br />` on
their own line all split; an inline `<br>` mid-text does not. N break lines
yield N+1 scenes: scene 0 carries the heading line, later scenes are the text
between breaks. `excerpt`'s `index` and the MCP `scenes` tool both build on it.
An out-of-range `--index` produces a `Miss::Index` (distinct stderr message
from `Miss::Heading`), reported like a missing heading — warned, skipped,
exit 0.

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
