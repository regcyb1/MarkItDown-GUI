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

const PROTOCOL: &str = "2025-06-18";
const TOOL: &str = "convert_to_markdown";

/// Serve requests until stdin closes.
pub fn run(base: ConvertOptions) -> Result<()> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle(&line, &base) {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}

/// One JSON-RPC message in, at most one reply out (notifications get none).
pub fn handle(line: &str, base: &ConvertOptions) -> Option<Value> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Some(error(Value::Null, -32700, "parse error")),
    };
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let id = id?; // notification (e.g. notifications/initialized): no reply
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str);
            json!({
                "protocolVersion": asked.unwrap_or(PROTOCOL),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "docdrop", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Convert local documents (PDF, Office, EPUB, email, images with OCR, …) to Markdown."
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": [tool_schema()] }),
        "tools/call" => call(&params, base),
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
        let name = params.get("name").and_then(Value::as_str).unwrap_or("");
        if name != TOOL {
            return Err(format!("unknown tool: {name}"));
        }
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

/// A local path from a plain path or `file://` URI. Network URIs are refused.
fn local_path(uri: &str) -> Result<PathBuf, String> {
    if let Some(rest) = uri.strip_prefix("file://") {
        // file:///abs/path or file://localhost/abs/path
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        return Ok(PathBuf::from(percent_decode(rest)));
    }
    if uri.contains("://") || uri.starts_with("data:") {
        return Err("Only local files are supported (DocDrop works offline). \
                    Download the file first, then pass its path."
            .into());
    }
    Ok(PathBuf::from(uri))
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
        assert_eq!(
            local_path("/a/b c.pdf").unwrap(),
            PathBuf::from("/a/b c.pdf")
        );
        assert_eq!(
            local_path("file:///a/b%20c.pdf").unwrap(),
            PathBuf::from("/a/b c.pdf")
        );
        assert_eq!(
            local_path("file://localhost/a.pdf").unwrap(),
            PathBuf::from("/a.pdf")
        );
        assert!(local_path("https://example.com/a.pdf").is_err());
        assert!(local_path("data:text/plain,hi").is_err());
    }

    #[test]
    fn protocol_basics() {
        let o = ConvertOptions::default();
        let init = handle(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#, &o).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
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
