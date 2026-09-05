# mx

`mx` extracts the content under one or more headings from a markdown file.
Each heading becomes its own section, bounded by the next heading of equal or
higher level. Sub-headings are returned when asked for explicitly, and are
included when you ask for an ancestor heading.

## Build

```
cargo build --release
```

The optimised binary lands at `target/release/mx`. Copy it somewhere on your
`$PATH` to use it as `mx`.

## Usage

```
mx <file> -s "Heading"
mx <file> -s "One","Two"
mx <file> -s "One" -s "Two"
mx <file> -s "Heading" --index 2
```

- `-s` / `--section` selects the headings to extract. Repeat the flag or
  comma-separate values to extract more than one; both forms are equivalent.
- `-i` / `--index` returns a single zero-based *scene* within a section, and
  requires exactly one `-s` (extracting a scene from several sections at once
  is rejected). Sections are split into scenes on lines that are just a `<br>`
  tag (`<br>`, `<br/>`, `<br />`). Scene 0 includes the heading line; later
  scenes are the text between `<br>` lines. An out-of-range index prints a
  warning to stderr and is skipped (exit 0), like a missing heading.
- The file path is a positional argument.
- `--help` shows the clap-generated help.

## MCP mode

```
mx --mcp
```

Runs `mx` as an [MCP](https://modelcontextprotocol.io) server over stdio so
other agents can call it as a tool. It speaks JSON-RPC 2.0 with newline-framed
messages and exposes three tools:

- `excerpt` — pull the content under one or more headings. Takes `sections`
  (an array of heading titles) plus either `file` (a path) or `content` (raw
  markdown). Pass an optional `index` to return a single scene (splitting on
  `<br>` lines, as with `--index`); `index` requires exactly one section.
- `scenes` — split one section on `<br>` lines and return its scenes as a
  separate item each, in order. Takes `section` (a single heading title) plus
  `file` or `content`.
- `list_headings` — list a document's headings in file order, so an agent
  knows what `excerpt` can pull. Takes `file` or `content`.

To register it with an MCP client, print a ready-made config block:

```
mx --mcp-config
```

This emits an `mcpServers` entry pointing at the current `mx` binary, e.g.:

```json
{
  "mcpServers": {
    "mx": {
      "command": "/path/to/mx",
      "args": ["--mcp"]
    }
  }
}
```

Paste it into your client's config (Claude Desktop, etc.). In Claude Code you
can instead run:

```
claude mcp add mx -- /path/to/mx --mcp
```

## How sections are bounded

```
# Chapter One              ← level 1
content

## Subsection 1A           ← level 2
more content

# Chapter Two              ← level 1, ends Chapter One's section
```

- Asking for `"Chapter One"` returns everything from `# Chapter One` up to
  (but not including) `# Chapter Two`, including `## Subsection 1A` and its
  content.
- Asking for `"Subsection 1A"` returns just the sub-section.
- If a title appears more than once, only the first instance is returned.
- When you request several headings, they are emitted in the order you asked
  for them, with a blank line between sections on output.
- Headings are matched case-sensitively against the file's heading text.

## Errors

- A missing file prints the OS error to stderr and exits 1.
- A requested heading that does not exist prints `mx: heading not found: 'X'`
  to stderr but the program otherwise continues and exits 0. Other matched
  headings are still printed, so the tool stays usable in pipelines even when
  a heading is misspelled.

## Limitations

- Only ATX-style headings (`#` … `######`) are recognised. Setext-style
  underlines (`Heading\n=======`) are not parsed.
- A heading must start at the first column of a line. Indented headings are
  treated as ordinary text.
