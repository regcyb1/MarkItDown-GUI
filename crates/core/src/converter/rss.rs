//! RSS 2.0 / RDF and Atom feeds → Markdown: feed title, then one section per item.

use super::native::html_to_markdown;
use super::xml::{elements, Elem};
use crate::{ConvertError, ConvertOptions};

/// Markdown and title for a feed.
pub(crate) fn convert(
    data: &[u8],
    opts: &ConvertOptions,
) -> Result<(String, Option<String>), ConvertError> {
    let text = String::from_utf8_lossy(data);
    let el = elements(&text).map_err(|e| ConvertError::InvalidDocument(format!("feed: {e}")))?;
    let child = |parent: usize, name: &str| {
        el.iter()
            .find(|e| e.parent == Some(parent) && e.name == name)
    };
    let child_text = |parent: usize, names: &[&str]| {
        names
            .iter()
            .filter_map(|n| child(parent, n))
            .map(|e| e.text.trim().to_string())
            .find(|t| !t.is_empty())
    };
    // The feed's own title: under <channel> (RSS) or the root <feed> (Atom).
    let head = el
        .iter()
        .position(|e| e.name == "channel" || e.name == "feed");
    let title = head.and_then(|h| child_text(h, &["title"]));
    let mut md = String::new();
    if let Some(t) = &title {
        md.push_str(&format!("# {t}\n\n"));
    }
    if let Some(d) = head.and_then(|h| child_text(h, &["description", "subtitle"])) {
        md.push_str(&format!("{}\n\n", rich(&d, opts)));
    }
    for (i, _) in el
        .iter()
        .enumerate()
        .filter(|(_, e)| e.name == "item" || e.name == "entry")
    {
        let t = child_text(i, &["title"]).unwrap_or_else(|| "(untitled)".into());
        md.push_str(&format!("## {t}\n\n"));
        let date = child_text(i, &["pubdate", "published", "updated", "date"]);
        let link = link(&el, i);
        let meta: Vec<String> = [
            date.map(|d| format!("*{d}*")),
            link.map(|l| format!("<{l}>")),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !meta.is_empty() {
            md.push_str(&format!("{}\n\n", meta.join(" · ")));
        }
        if let Some(body) = child_text(i, &["encoded", "content", "description", "summary"]) {
            md.push_str(&format!("{}\n\n", rich(&body, opts)));
        }
    }
    Ok((md, title))
}

/// RSS `<link>text</link>` or Atom `<link href=… rel="alternate"?>`.
fn link(el: &[Elem], item: usize) -> Option<String> {
    let links = el
        .iter()
        .filter(|e| e.parent == Some(item) && e.name == "link");
    let mut first = None;
    for l in links {
        let v = l
            .attr("href")
            .map(str::to_string)
            .or_else(|| Some(l.text.trim().to_string()));
        let v = v.filter(|v| !v.is_empty());
        if l.attr("rel").is_none_or(|r| r == "alternate") && v.is_some() {
            return v;
        }
        first = first.or(v);
    }
    first
}

/// Feed text is often HTML; convert it, falling back to the raw text.
fn rich(s: &str, opts: &ConvertOptions) -> String {
    if s.contains('<') {
        if let Ok(md) = html_to_markdown(s.as_bytes(), opts) {
            return md.trim().to_string();
        }
    }
    s.to_string()
}
