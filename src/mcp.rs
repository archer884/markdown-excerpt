use std::fs;
use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

const PROTOCOL_VERSION: &str = "2025-06-18";

pub fn serve() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }

        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => {
                write_message(&mut stdout, &error(&Value::Null, -32700, "parse error"))?;
                continue;
            }
        };

        if let Some(resp) = handle(&req) {
            write_message(&mut stdout, &resp)?;
        }
    }

    Ok(())
}

fn write_message(out: &mut impl Write, msg: &Value) -> io::Result<()> {
    let line = serde_json::to_string(msg).expect("serialize response");
    writeln!(out, "{line}")?;
    out.flush()
}

fn handle(req: &Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");

    match method {
        "initialize" => id.map(|id| success(&id, initialize_result(req))),
        "tools/list" => id.map(|id| success(&id, tools_list_result())),
        "tools/call" => id.map(|id| success(&id, tools_call_result(req))),
        "ping" => id.map(|id| success(&id, json!({}))),
        _ if method.starts_with("notifications/") => None,
        _ => id.map(|id| error(&id, -32601, "method not found")),
    }
}

fn success(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn initialize_result(req: &Value) -> Value {
    let version = req["params"]["protocolVersion"]
        .as_str()
        .unwrap_or(PROTOCOL_VERSION);

    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "mx", "version": env!("CARGO_PKG_VERSION") }
    })
}

fn tools_list_result() -> Value {
    let source = json!({
        "file": {
            "type": "string",
            "description": "Path to a markdown file to read."
        },
        "content": {
            "type": "string",
            "description": "Markdown content to read directly, instead of `file`."
        }
    });

    json!({
        "tools": [
            {
                "name": "excerpt",
                "description": "Extract the content under one or more markdown headings. \
                    Each requested heading returns everything from that heading up to the \
                    next heading of equal or higher level, including nested sub-headings. \
                    Provide either `file` or `content`. Pass `index` to return a single \
                    scene when a section is split on `<br>` lines; use the `scenes` tool to \
                    list all of a section's scenes.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "file": source["file"],
                        "content": source["content"],
                        "sections": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Heading titles to extract, matched case-sensitively."
                        },
                        "index": {
                            "type": "integer",
                            "minimum": 0,
                            "description": "Zero-based scene index within each requested \
                                section, splitting its content on `<br>` lines. Omit to \
                                return the whole section."
                        }
                    },
                    "required": ["sections"]
                }
            },
            {
                "name": "list_headings",
                "description": "List the headings in a markdown document, in file order, \
                    so you know what `excerpt` can pull. Provide either `file` or `content`.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "file": source["file"],
                        "content": source["content"]
                    }
                }
            },
            {
                "name": "scenes",
                "description": "Split a single section on `<br>` lines and return its scenes \
                    as separate items, in order. Scene 0 includes the heading line; later \
                    scenes are the text between `<br>` lines. Provide either `file` or \
                    `content`.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "file": source["file"],
                        "content": source["content"],
                        "section": {
                            "type": "string",
                            "description": "The heading title whose scenes to return, \
                                matched case-sensitively."
                        }
                    },
                    "required": ["section"]
                }
            },
            {
                "name": "metadata",
                "description": "Return compact JSON metadata for a markdown document's \
                    structure. Call this before `excerpt` or `scenes` when you need exact \
                    heading titles, levels, or scene counts — do not guess. Omit `section` \
                    for a document outline (`level`, `title`, `scene_count` per heading). \
                    Pass `section` for that section's per-scene `chars`/`lines`. Pass \
                    `section` and `index` for one scene. Provide either `file` or `content`.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "file": source["file"],
                        "content": source["content"],
                        "section": {
                            "type": "string",
                            "description": "Heading title to inspect, matched case-sensitively. \
                                Omit for the whole-document outline."
                        },
                        "index": {
                            "type": "integer",
                            "minimum": 0,
                            "description": "Zero-based scene index within `section`. \
                                Requires `section`."
                        }
                    }
                }
            }
        ]
    })
}

fn tools_call_result(req: &Value) -> Value {
    let params = &req["params"];
    let args = &params["arguments"];

    match params["name"].as_str().unwrap_or("") {
        "excerpt" => run_excerpt(args),
        "list_headings" => run_list_headings(args),
        "scenes" => run_scenes(args),
        "metadata" => run_metadata(args),
        other => text_result(format!("mx: unknown tool '{other}'"), true),
    }
}

fn run_excerpt(args: &Value) -> Value {
    let content = match load_content(args) {
        Ok(c) => c,
        Err(e) => return text_result(e, true),
    };

    let headings: Vec<String> = args["sections"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    if headings.is_empty() {
        return text_result(
            "mx: 'sections' must be a non-empty array of heading titles".to_string(),
            true,
        );
    }

    let index = args["index"].as_u64().map(|n| n as usize);

    if index.is_some() && headings.len() != 1 {
        return text_result("mx: 'index' requires exactly one section".to_string(), true);
    }

    let (output, missing) = crate::excerpt(&content, &headings, index);

    if output.is_empty() && !missing.is_empty() {
        let detail = missing
            .iter()
            .map(|m| m.to_string())
            .collect::<Vec<_>>()
            .join("; ");
        return text_result(detail, true);
    }

    text_result(output, false)
}

fn run_scenes(args: &Value) -> Value {
    let content = match load_content(args) {
        Ok(c) => c,
        Err(e) => return text_result(e, true),
    };

    let Some(heading) = args["section"].as_str() else {
        return text_result("mx: 'section' must be a heading title".to_string(), true);
    };

    match crate::parse_sections(&content)
        .into_iter()
        .find(|s| s.title == heading)
    {
        Some(section) => multi_text_result(crate::split_scenes(&section.content)),
        None => text_result(format!("mx: heading not found: '{heading}'"), true),
    }
}

fn run_list_headings(args: &Value) -> Value {
    let content = match load_content(args) {
        Ok(c) => c,
        Err(e) => return text_result(e, true),
    };

    let titles: Vec<String> = crate::parse_sections(&content)
        .into_iter()
        .map(|s| s.title)
        .collect();

    if titles.is_empty() {
        return text_result("mx: no headings found".to_string(), false);
    }

    text_result(titles.join("\n"), false)
}

fn run_metadata(args: &Value) -> Value {
    let content = match load_content(args) {
        Ok(c) => c,
        Err(e) => return text_result(e, true),
    };

    let section = args.get("section").and_then(Value::as_str);
    let index = args
        .get("index")
        .and_then(Value::as_u64)
        .map(|n| n as usize);

    match crate::metadata(&content, section, index) {
        Ok(value) => text_result(value.to_string(), false),
        Err(e) => text_result(e, true),
    }
}

fn load_content(args: &Value) -> Result<String, String> {
    if let Some(content) = args.get("content").and_then(Value::as_str) {
        return Ok(content.to_string());
    }

    if let Some(file) = args.get("file").and_then(Value::as_str) {
        return fs::read_to_string(file).map_err(|e| format!("mx: {file}: {e}"));
    }

    Err("mx: provide either 'file' or 'content'".to_string())
}

fn text_result(text: String, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error
    })
}

fn multi_text_result(texts: Vec<String>) -> Value {
    let content: Vec<Value> = texts
        .into_iter()
        .map(|text| json!({ "type": "text", "text": text }))
        .collect();

    json!({ "content": content, "isError": false })
}
