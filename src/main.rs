use std::{fs, io, process};

use clap::Parser;

#[derive(Parser)]
#[command(name = "mx")]
struct Opts {
    file: String,

    #[arg(short = 's', long = "section", value_delimiter = ',')]
    headings: Vec<String>,
}

struct Section {
    title: String,
    content: String,
}

fn main() {
    if let Err(e) = run(Opts::parse()) {
        eprintln!("{e}");
        process::exit(1);
    }
}

fn run(opts: Opts) -> io::Result<()> {
    let content = fs::read_to_string(&opts.file)?;
    let sections = parse_sections(&content);

    let mut first = true;

    for heading in &opts.headings {
        let matches: Vec<_> = sections.iter().filter(|s| s.title == *heading).collect();

        if matches.is_empty() {
            eprintln!("mx: heading not found: '{}'", heading);
            continue;
        }

        for section in matches {
            if !first {
                println!();
            }
            print!("{}", section.content);
            first = false;
        }
    }

    Ok(())
}

fn parse_sections(content: &str) -> Vec<Section> {
    let lines: Vec<_> = content.lines().collect();
    let mut headings: Vec<(usize, usize, String)> = Vec::new();

    for (i, line) in lines.iter().enumerate() {
        if let Some((level, title)) = parse_heading(line) {
            headings.push((i, level, title));
        }
    }

    let mut sections = Vec::new();

    for (i, &(line_idx, level, ref title)) in headings.iter().enumerate() {
        let end_line = headings[i + 1..]
            .iter()
            .find(|&&(_, l, _)| l <= level)
            .map(|&(li, _, _)| li)
            .unwrap_or(lines.len());

        let content = lines[line_idx..end_line].join("\n") + "\n";
        sections.push(Section {
            title: title.clone(),
            content,
        });
    }

    sections
}

fn parse_heading(line: &str) -> Option<(usize, String)> {
    if !line.starts_with('#') {
        return None;
    }

    let mut level = 0;

    for c in line.chars() {
        if c == '#' {
            level += 1;
        } else {
            break;
        }
    }

    if level == 0 || level > 6 {
        return None;
    }

    let rest = &line[level..];
    if !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }

    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }

    Some((level, rest.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sections(content: &str) -> Vec<(String, String)> {
        parse_sections(content)
            .into_iter()
            .map(|s| (s.title, s.content))
            .collect()
    }

    #[test]
    fn parse_heading_basic() {
        assert_eq!(parse_heading("# Title"), Some((1, "Title".to_string())));
    }

    #[test]
    fn parse_heading_all_levels() {
        for n in 1..=6 {
            let hashes = "#".repeat(n);
            let line = format!("{hashes} A");
            assert_eq!(parse_heading(&line), Some((n, "A".to_string())));
        }
    }

    #[test]
    fn parse_heading_too_many_hashes() {
        assert_eq!(parse_heading("####### A"), None);
    }

    #[test]
    fn parse_heading_requires_space() {
        assert_eq!(parse_heading("#hashtag"), None);
        assert_eq!(parse_heading(" # A"), None);
    }

    #[test]
    fn parse_heading_empty_title() {
        assert_eq!(parse_heading("# "), None);
        assert_eq!(parse_heading("######"), None);
    }

    #[test]
    fn parse_heading_trims_title() {
        assert_eq!(
            parse_heading("#   Spaced   "),
            Some((1, "Spaced".to_string()))
        );
    }

    #[test]
    fn parse_sections_empty() {
        assert!(parse_sections("").is_empty());
    }

    #[test]
    fn parse_sections_no_headings() {
        assert!(parse_sections("just text\nmore text\n").is_empty());
    }

    #[test]
    fn parse_sections_single() {
        let s = sections("# Title\nbody\n");
        assert_eq!(s, vec![("Title".into(), "# Title\nbody\n".into())]);
    }

    #[test]
    fn parse_sections_sibling_headings_split() {
        let s = sections("# A\na\n# B\nb\n");
        assert_eq!(
            s,
            vec![
                ("A".into(), "# A\na\n".into()),
                ("B".into(), "# B\nb\n".into()),
            ]
        );
    }

    #[test]
    fn parse_sections_nested_headings_are_both_sections() {
        let s = sections("# A\n## B\nbody\n");
        assert_eq!(
            s,
            vec![
                ("A".into(), "# A\n## B\nbody\n".into()),
                ("B".into(), "## B\nbody\n".into()),
            ]
        );
    }

    #[test]
    fn parse_sections_subheading_ends_at_higher_level() {
        let s = sections("## B\nbody1\n# A\nbody2\n");
        assert_eq!(
            s,
            vec![
                ("B".into(), "## B\nbody1\n".into()),
                ("A".into(), "# A\nbody2\n".into()),
            ]
        );
    }

    #[test]
    fn parse_sections_heading_at_eof() {
        let s = sections("# A\nbody\n# B");
        assert_eq!(
            s,
            vec![
                ("A".into(), "# A\nbody\n".into()),
                ("B".into(), "# B\n".into()),
            ]
        );
    }

    #[test]
    fn parse_sections_hash_without_space_is_content() {
        let s = sections("# A\n#hashtag\nbody\n");
        assert_eq!(s, vec![("A".into(), "# A\n#hashtag\nbody\n".into())]);
    }

    #[test]
    fn parse_sections_duplicate_titles_both_match() {
        let s = sections("# X\nfirst\n# X\nsecond\n");
        assert_eq!(
            s,
            vec![
                ("X".into(), "# X\nfirst\n".into()),
                ("X".into(), "# X\nsecond\n".into()),
            ]
        );
    }
}
