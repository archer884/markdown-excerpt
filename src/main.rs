mod mcp;

use std::{fs, io, process};

use clap::Parser;

#[derive(Parser)]
#[command(name = "mx")]
struct Opts {
    #[arg(required_unless_present_any = ["mcp", "mcp_config"])]
    file: Option<String>,

    #[arg(short = 's', long = "section", value_delimiter = ',')]
    headings: Vec<String>,

    #[arg(short = 'i', long = "index")]
    index: Option<usize>,

    #[arg(long = "mcp", conflicts_with_all = ["file", "headings", "index", "mcp_config"])]
    mcp: bool,

    #[arg(long = "mcp-config", conflicts_with_all = ["file", "headings", "index"])]
    mcp_config: bool,
}

struct Section {
    level: usize,
    title: String,
    content: String,
}

#[derive(Debug, PartialEq)]
enum Miss {
    Heading(String),
    Index {
        heading: String,
        index: usize,
        count: usize,
    },
}

impl std::fmt::Display for Miss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Miss::Heading(h) => write!(f, "mx: heading not found: '{h}'"),
            Miss::Index {
                heading,
                index,
                count,
            } => write!(
                f,
                "mx: section '{heading}' has no scene at index {index} (has {count})"
            ),
        }
    }
}

fn main() {
    if let Err(e) = run(Opts::parse()) {
        eprintln!("{e}");
        process::exit(1);
    }
}

fn run(opts: Opts) -> io::Result<()> {
    if opts.mcp_config {
        print_mcp_config();
        return Ok(());
    }

    if opts.mcp {
        return mcp::serve();
    }

    if opts.index.is_some() && opts.headings.len() != 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mx: --index requires exactly one --section",
        ));
    }

    let file = opts
        .file
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "mx: no file given"))?;
    let content = fs::read_to_string(&file)?;
    let (output, missing) = excerpt(&content, &opts.headings, opts.index);

    for miss in &missing {
        eprintln!("{miss}");
    }

    print!("{output}");

    Ok(())
}

fn print_mcp_config() {
    let command = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(String::from))
        .unwrap_or_else(|| "mx".to_string());

    let config = serde_json::json!({
        "mcpServers": {
            "mx": {
                "command": command,
                "args": ["--mcp"]
            }
        }
    });

    println!("{}", serde_json::to_string_pretty(&config).unwrap());
}

fn excerpt(content: &str, headings: &[String], index: Option<usize>) -> (String, Vec<Miss>) {
    let sections = parse_sections(content);

    let mut output = String::new();
    let mut missing = Vec::new();
    let mut first = true;

    for heading in headings {
        let Some(section) = sections.iter().find(|s| s.title == *heading) else {
            missing.push(Miss::Heading(heading.clone()));
            continue;
        };

        let chunk = match index {
            None => section.content.clone(),
            Some(i) => {
                let scenes = split_scenes(&section.content);
                match scenes.get(i) {
                    Some(scene) => scene.clone(),
                    None => {
                        missing.push(Miss::Index {
                            heading: heading.clone(),
                            index: i,
                            count: scenes.len(),
                        });
                        continue;
                    }
                }
            }
        };

        if !first {
            output.push('\n');
        }
        output.push_str(&chunk);
        first = false;
    }

    (output, missing)
}

fn split_scenes(content: &str) -> Vec<String> {
    let mut scenes = Vec::new();
    let mut current = String::new();

    for line in content.lines() {
        if is_break_line(line) {
            scenes.push(std::mem::take(&mut current));
        } else {
            current.push_str(line);
            current.push('\n');
        }
    }

    scenes.push(current);
    scenes
}

fn is_break_line(line: &str) -> bool {
    let compact: String = line
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();

    compact == "<br>" || compact == "<br/>"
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
            level,
            title: title.clone(),
            content,
        });
    }

    sections
}

fn metadata(
    content: &str,
    section: Option<&str>,
    index: Option<usize>,
) -> Result<serde_json::Value, String> {
    if index.is_some() && section.is_none() {
        return Err("mx: 'index' requires a section".to_string());
    }

    let sections = parse_sections(content);

    match (section, index) {
        (None, None) => Ok(serde_json::json!({
            "headings": sections.iter().map(|s| {
                serde_json::json!({
                    "level": s.level,
                    "title": s.title,
                    "scene_count": split_scenes(&s.content).len()
                })
            }).collect::<Vec<_>>()
        })),
        (Some(heading), None) => {
            let s = sections
                .iter()
                .find(|s| s.title == heading)
                .ok_or_else(|| format!("mx: heading not found: '{heading}'"))?;
            let scenes = split_scenes(&s.content);
            Ok(serde_json::json!({
                "level": s.level,
                "title": s.title,
                "scene_count": scenes.len(),
                "scenes": scenes.iter().enumerate().map(|(i, scene)| {
                    serde_json::json!({
                        "index": i,
                        "chars": scene.chars().count(),
                        "lines": scene.lines().count()
                    })
                }).collect::<Vec<_>>()
            }))
        }
        (Some(heading), Some(i)) => {
            let s = sections
                .iter()
                .find(|s| s.title == heading)
                .ok_or_else(|| format!("mx: heading not found: '{heading}'"))?;
            let scenes = split_scenes(&s.content);
            match scenes.get(i) {
                Some(scene) => Ok(serde_json::json!({
                    "index": i,
                    "chars": scene.chars().count(),
                    "lines": scene.lines().count(),
                    "title": s.title,
                    "level": s.level
                })),
                None => Err(format!(
                    "mx: section '{heading}' has no scene at index {i} (has {})",
                    scenes.len()
                )),
            }
        }
        (None, Some(_)) => unreachable!(),
    }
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
    fn excerpt_single_heading() {
        let (out, missing) = excerpt("# A\nbody\n# B\nb\n", &["A".into()], None);
        assert_eq!(out, "# A\nbody\n");
        assert!(missing.is_empty());
    }

    #[test]
    fn excerpt_blank_line_separates_matches() {
        let (out, missing) = excerpt("# A\na\n# B\nb\n", &["A".into(), "B".into()], None);
        assert_eq!(out, "# A\na\n\n# B\nb\n");
        assert!(missing.is_empty());
    }

    #[test]
    fn excerpt_reports_missing_and_keeps_found() {
        let (out, missing) = excerpt("# A\na\n", &["Nope".into(), "A".into()], None);
        assert_eq!(out, "# A\na\n");
        assert_eq!(missing, vec![Miss::Heading("Nope".into())]);
    }

    #[test]
    fn excerpt_returns_only_first_instance() {
        let (out, missing) = excerpt("# X\nfirst\n# X\nsecond\n", &["X".into()], None);
        assert_eq!(out, "# X\nfirst\n");
        assert!(missing.is_empty());
    }

    #[test]
    fn excerpt_all_missing_is_empty() {
        let (out, missing) = excerpt("# A\na\n", &["X".into(), "Y".into()], None);
        assert!(out.is_empty());
        assert_eq!(
            missing,
            vec![Miss::Heading("X".into()), Miss::Heading("Y".into())]
        );
    }

    #[test]
    fn excerpt_index_selects_scene() {
        let content = "# S\nintro\n<br>\nscene two\n<br>\nscene three\n";
        let (out, missing) = excerpt(content, &["S".into()], Some(1));
        assert_eq!(out, "scene two\n");
        assert!(missing.is_empty());

        let (out, _) = excerpt(content, &["S".into()], Some(0));
        assert_eq!(out, "# S\nintro\n");
    }

    #[test]
    fn excerpt_index_out_of_range_reports() {
        let (out, missing) = excerpt("# S\nonly\n", &["S".into()], Some(3));
        assert!(out.is_empty());
        assert_eq!(
            missing,
            vec![Miss::Index {
                heading: "S".into(),
                index: 3,
                count: 1,
            }]
        );
    }

    #[test]
    fn split_scenes_variants_and_count() {
        assert_eq!(split_scenes("a\nb\n"), vec!["a\nb\n"]);
        assert_eq!(
            split_scenes("a\n<br>\nb\n<br/>\nc\n<br />\nd\n"),
            vec!["a\n", "b\n", "c\n", "d\n"]
        );
    }

    #[test]
    fn split_scenes_ignores_inline_br() {
        assert_eq!(split_scenes("a <br> b\n"), vec!["a <br> b\n"]);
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

    #[test]
    fn metadata_document_outline() {
        let content = "# A\na\n<br>\nb\n## B\nc\n";
        let meta = metadata(content, None, None).unwrap();
        assert_eq!(
            meta,
            serde_json::json!({
                "headings": [
                    { "level": 1, "title": "A", "scene_count": 2 },
                    { "level": 2, "title": "B", "scene_count": 1 }
                ]
            })
        );
    }

    #[test]
    fn metadata_empty_document() {
        let meta = metadata("", None, None).unwrap();
        assert_eq!(meta, serde_json::json!({ "headings": [] }));
    }

    #[test]
    fn metadata_section_with_scenes() {
        let content = "# S\nintro\n<br>\nscene two\n<br>\nscene three\n";
        let meta = metadata(content, Some("S"), None).unwrap();
        assert_eq!(meta["level"], 1);
        assert_eq!(meta["title"], "S");
        assert_eq!(meta["scene_count"], 3);
        assert_eq!(meta["scenes"].as_array().unwrap().len(), 3);
        assert_eq!(meta["scenes"][0]["index"], 0);
        assert_eq!(meta["scenes"][1]["index"], 1);
        assert!(meta["scenes"][0]["chars"].as_u64().unwrap() > 0);
        assert!(meta["scenes"][0]["lines"].as_u64().unwrap() > 0);
        assert!(
            !meta["scenes"][0]
                .as_object()
                .unwrap()
                .contains_key("preview")
        );
    }

    #[test]
    fn metadata_scene_by_index() {
        let content = "# S\nintro\n<br>\nscene two\n";
        let meta = metadata(content, Some("S"), Some(1)).unwrap();
        assert_eq!(meta["index"], 1);
        assert_eq!(meta["title"], "S");
        assert_eq!(meta["level"], 1);
        assert_eq!(meta["chars"], "scene two\n".chars().count() as u64);
        assert_eq!(meta["lines"], 1);
    }

    #[test]
    fn metadata_index_requires_section() {
        let err = metadata("# A\na\n", None, Some(0)).unwrap_err();
        assert_eq!(err, "mx: 'index' requires a section");
    }

    #[test]
    fn metadata_heading_not_found() {
        let err = metadata("# A\na\n", Some("Nope"), None).unwrap_err();
        assert_eq!(err, "mx: heading not found: 'Nope'");
    }

    #[test]
    fn metadata_index_out_of_range() {
        let err = metadata("# S\nonly\n", Some("S"), Some(3)).unwrap_err();
        assert_eq!(err, "mx: section 'S' has no scene at index 3 (has 1)");
    }

    #[test]
    fn parse_sections_stores_level() {
        let secs = parse_sections("# A\n## B\n");
        assert_eq!(secs[0].level, 1);
        assert_eq!(secs[1].level, 2);
    }
}
