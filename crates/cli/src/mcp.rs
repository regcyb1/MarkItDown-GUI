//! `docdrop mcp`: a Model Context Protocol server on stdin/stdout, so AI apps
//! (Claude Desktop, Claude Code, IDEs…) can convert local documents.
//!
//! Newline-delimited JSON-RPC 2.0. One tool: `convert_to_markdown`. Local files
//! only (paths or `file://` URIs): DocDrop never fetches anything over the network.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use anyhow::Result;
use docdrop_core::{convert_file, ConvertOptions};
use serde_json::{json, Value};

/// Protocol versions we speak, newest first.
const PROTOCOLS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
/// Longest Markdown returned in one reply (characters); longer output is cut with a note.
const MAX_TEXT_CHARS: usize = 1_000_000;
const TOOL: &str = "convert_to_markdown";

/// Serve requests until stdin closes.
pub fn run(base: ConvertOptions) -> Result<()> {
    let mut stdin = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    let mut buf = Vec::new();
    loop {
        buf.clear();
        if stdin.read_until(b'\n', &mut buf)? == 0 {
            return Ok(()); // EOF
        }
        // A bad line gets a parse error; the server keeps going.
        let reply = match std::str::from_utf8(&buf) {
            Ok(line) if line.trim().is_empty() => continue,
            Ok(line) => handle(line, &base),
            Err(_) => Some(error(Value::Null, -32700, "parse error: not UTF-8")),
        };
        if let Some(reply) = reply {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
}

/// One JSON-RPC message in, at most one reply out (notifications get none).
pub fn handle(line: &str, base: &ConvertOptions) -> Option<Value> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Some(error(Value::Null, -32700, "parse error")),
    };
    if !msg.is_object() {
        return Some(error(
            Value::Null,
            -32600,
            "invalid request (batches are not supported)",
        ));
    }
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str);
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let id = id?; // notification (e.g. notifications/initialized): no reply
    let Some(method) = method else {
        return Some(error(id, -32600, "invalid request: no method"));
    };
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str);
            // Echo the client's version only if we speak it; else offer our newest.
            let version = PROTOCOLS
                .iter()
                .find(|v| Some(**v) == asked)
                .unwrap_or(&PROTOCOLS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "docdrop", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Convert local documents (PDF, Office, EPUB, email, images with OCR, …) to Markdown."
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": [tool_schema()] }),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            if name != TOOL {
                return Some(error(id, -32602, &format!("unknown tool: {name}")));
            }
            call(&params, base)
        }
        _ => return Some(error(id, -32601, &format!("method not found: {method}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tool_schema() -> Value {
    json!({
        "name": TOOL,
        "description": "Convert a local document to Markdown. Supports PDF (with OCR for scans), \
            DOCX, PPTX, XLSX, XLS, EPUB, Outlook MSG, ZIP, CSV, JSON, HTML, XML, RSS/Atom, Jupyter \
            notebooks, source code and images. Local files only.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "uri": {
                    "type": "string",
                    "description": "Absolute file path or file:// URI of the document."
                },
                "ocr": {
                    "type": "boolean",
                    "description": "Read text in images and scanned pages (default true)."
                },
                "ocr_lang": {
                    "type": "string",
                    "description": "Tesseract language codes for non-Latin scripts, e.g. nep, hin+eng."
                }
            },
            "required": ["uri"]
        }
    })
}

fn call(params: &Value, base: &ConvertOptions) -> Value {
    let outcome = (|| -> Result<String, String> {
        let args = params.get("arguments").cloned().unwrap_or(Value::Null);
        let uri = args
            .get("uri")
            .and_then(Value::as_str)
            .ok_or("missing \"uri\"")?;
        let path = local_path(uri)?;
        let mut opts = base.clone();
        if let Some(ocr) = args.get("ocr").and_then(Value::as_bool) {
            opts.ocr = ocr;
        }
        if let Some(lang) = args.get("ocr_lang").and_then(Value::as_str) {
            opts.ocr_lang = Some(lang.to_string());
        }
        let r = convert_file(&path, &opts).map_err(|e| e.to_string())?;
        if r.markdown.trim().is_empty() {
            return Err(format!("No text found. {}", r.warnings.join(" ")));
        }
        let mut text = r.markdown;
        if text.chars().count() > MAX_TEXT_CHARS {
            text = text.chars().take(MAX_TEXT_CHARS).collect();
            text.push_str("\n\n<!-- docdrop: output cut at 1,000,000 characters -->\n");
        }
        if !r.warnings.is_empty() {
            text.push_str(&format!(
                "\n\n<!-- docdrop warnings: {} -->\n",
                r.warnings.join(" | ")
            ));
        }
        Ok(text)
    })();
    match outcome {
        Ok(text) => json!({ "content": [{ "type": "text", "text": text }], "isError": false }),
        Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
    }
}

/// An absolute local path from a plain path or `file://` URI. Anything that
/// could reach the network (URLs, `file://host/…`, Windows UNC/device paths,
/// macOS `/net/…` automounts) is refused.
fn local_path(uri: &str) -> Result<PathBuf, String> {
    let path = if let Some(rest) = uri.strip_prefix("file://") {
        // file:///abs/path or file://localhost/abs/path; any other host is remote.
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            return Err(format!(
                "Only local files are supported, not files on \"{host}\"."
            ));
        }
        let mut p = percent_decode(path);
        // file:///C:/x.pdf → C:/x.pdf
        let b = p.as_bytes();
        if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' {
            p.remove(0);
        }
        p
    } else if uri.contains("://") || uri.starts_with("data:") {
        return Err("Only local files are supported (DocDrop works offline). \
                    Download the file first, then pass its path."
            .into());
    } else {
        uri.to_string()
    };
    check_local(&path)?;
    Ok(PathBuf::from(path))
}

/// Refuse relative paths and anything that names a network location.
fn check_local(path: &str) -> Result<(), String> {
    let lower = path.to_ascii_lowercase().replace("/./", "/");
    let remote = path.starts_with("\\\\")
        || path.starts_with("//")
        || lower.starts_with("/net/")
        || lower.starts_with("\\\\?\\unc\\");
    if remote {
        return Err(
            "Network paths are not supported; copy the file to this computer first.".into(),
        );
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        if let Some(Component::Prefix(p)) = std::path::Path::new(path).components().next() {
            if !matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
                return Err("Network and device paths are not supported.".into());
            }
        }
    }
    if !std::path::Path::new(path).is_absolute() {
        return Err(format!("Give an absolute path (got \"{path}\")."));
    }
    Ok(())
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris() {
        #[cfg(unix)]
        {
            let ok = |u: &str, p: &str| assert_eq!(local_path(u).unwrap(), PathBuf::from(p), "{u}");
            ok("/a/b c.pdf", "/a/b c.pdf");
            ok("file:///a/b%20c.pdf", "/a/b c.pdf");
            ok("file://localhost/a.pdf", "/a.pdf");
        }
        #[cfg(windows)]
        assert_eq!(
            local_path("file:///C:/x.pdf").unwrap(),
            PathBuf::from("C:/x.pdf")
        );
        for bad in [
            "https://example.com/a.pdf",
            "data:text/plain,hi",
            "file://server/share/a.pdf",
            "file:////server/share/a.pdf",
            r"\\server\share\a.pdf",
            r"\\?\UNC\server\share\a.pdf",
            "//server/share/a.pdf",
            "/net/server/a.pdf",
            "/NET/server/a.pdf",
            "/./net/server/a.pdf",
            "relative/a.pdf",
        ] {
            assert!(local_path(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn protocol_basics() {
        let o = ConvertOptions::default();
        let init = handle(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#, &o).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        let future = handle(r#"{"jsonrpc":"2.0","id":9,"method":"initialize","params":{"protocolVersion":"2099-01-01"}}"#, &o).unwrap();
        assert_eq!(future["result"]["protocolVersion"], PROTOCOLS[0]);
        assert_eq!(handle("[1,2]", &o).unwrap()["error"]["code"], -32600);
        assert_eq!(handle(r#"{"id":5}"#, &o).unwrap()["error"]["code"], -32600);
        let tool = handle(
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"x"}}"#,
            &o,
        )
        .unwrap();
        assert_eq!(tool["error"]["code"], -32602);
        assert_eq!(init["result"]["serverInfo"]["name"], "docdrop");
        assert!(handle(
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            &o
        )
        .is_none());
        let list = handle(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#, &o).unwrap();
        assert_eq!(list["result"]["tools"][0]["name"], TOOL);
        let bad = handle(r#"{"jsonrpc":"2.0","id":3,"method":"nope"}"#, &o).unwrap();
        assert_eq!(bad["error"]["code"], -32601);
        assert_eq!(handle("{oops", &o).unwrap()["error"]["code"], -32700);
        let web = handle(
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"convert_to_markdown","arguments":{"uri":"https://x.test/a.pdf"}}}"#,
            &o,
        )
        .unwrap();
        assert_eq!(web["result"]["isError"], true);
    }
}
