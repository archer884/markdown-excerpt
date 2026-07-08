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
```

- `-s` / `--section` selects the headings to extract. Repeat the flag or
  comma-separate values to extract more than one; both forms are equivalent.
- The file path is a positional argument.
- `--help` shows the clap-generated help.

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
- Duplicate titles all match, in the order they appear in the file, with a
  blank line between matched sections on output.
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
