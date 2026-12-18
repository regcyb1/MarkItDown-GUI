//! RSS 2.0 / RDF and Atom feeds → Markdown: feed title, then one section per item.

use super::native::html_to_markdown;
use super::xml::{elements, Elem};
use crate::{ConvertError, ConvertOptions};

/// Markdown and title for a feed.
pub(crate) fn convert(
    data: &[u8],
    opts: &ConvertOptions,
) -> Result<(String, Option<String>), ConvertError> {
    let text = super::xml::decode(data);
    let xml: &str = &text;
    let el = elements(xml).map_err(|e| ConvertError::InvalidDocument(format!("feed: {e}")))?;
    // Children of each element, built once so every lookup below is linear.
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); el.len()];
    for (i, e) in el.iter().enumerate() {
        if let Some(p) = e.parent {
            kids[p].push(i);
        }
    }
    let child = |parent: usize, name: &str| {
        kids[parent]
            .iter()
            .map(|&i| &el[i])
            .find(|e| e.name == name)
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
        let link = link(&el, &kids[i]);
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
        if let Some(body) = body(&el, &kids, xml, i, opts) {
            md.push_str(&format!("{body}\n\n"));
        }
    }
    Ok((md, title))
}

/// Item body as Markdown. RSS bodies are (escaped) HTML; Atom `content` /
/// `summary` follow their `type`: `text` (the default) is literal, `html` is
/// escaped HTML, `xhtml` is inline markup.
fn body(
    el: &[Elem],
    kids: &[Vec<usize>],
    xml: &str,
    item: usize,
    opts: &ConvertOptions,
) -> Option<String> {
    let atom = el[item].name == "entry";
    for name in ["encoded", "content", "description", "summary"] {
        let Some(&i) = kids[item].iter().find(|&&c| el[c].name == name) else {
            continue;
        };
        let e = &el[i];
        let kind = e.attr("type").unwrap_or(if atom { "text" } else { "html" });
        let markup = kind == "xhtml" || (e.text.trim().is_empty() && !kids[i].is_empty());
        let md = if markup {
            html_to_markdown(e.inner(xml).as_bytes(), opts).unwrap_or_default()
        } else if atom && (kind == "text" || kind.starts_with("text/plain")) {
            e.text.trim().to_string()
        } else {
            rich(e.text.trim(), opts)
        };
        let md = md.trim().to_string();
        if !md.is_empty() {
            return Some(md);
        }
    }
    None
}

/// RSS `<link>text</link>` or Atom `<link href=… rel="alternate"?>`.
fn link(el: &[Elem], kids: &[usize]) -> Option<String> {
    let links = kids.iter().map(|&i| &el[i]).filter(|e| e.name == "link");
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atom_xhtml_body_is_kept() {
        let feed = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>F</title><entry><title>E</title>
<content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p>KEEP_THIS_BODY <b>bold</b></p></div></content></entry></feed>"#;
        let (md, _) = convert(feed, &ConvertOptions::default()).unwrap();
        assert!(md.contains("KEEP_THIS_BODY **bold**"), "{md}");
    }

    #[test]
    fn atom_text_types() {
        let entry =
            |c: &str| format!(r#"<feed><title>F</title><entry><title>E</title>{c}</entry></feed>"#);
        let md = |c: &str| {
            convert(entry(c).as_bytes(), &ConvertOptions::default())
                .unwrap()
                .0
        };
        let plain = md(r#"<content type="text">Use &lt;placeholder&gt; here.</content>"#);
        assert!(plain.contains("Use <placeholder> here."), "{plain}");
        let default = md("<summary>Use &lt;x&gt; too.</summary>");
        assert!(default.contains("Use <x> too."), "{default}");
        let html =
            md(r#"<content type="html">&lt;p&gt;Hi &lt;b&gt;there&lt;/b&gt;&lt;/p&gt;</content>"#);
        assert!(html.contains("Hi **there**"), "{html}");
    }

    #[test]
    fn latin1_feed_keeps_accents() {
        let xml = r#"<?xml version="1.0" encoding="ISO-8859-1"?>
<rss version="2.0"><channel><title>Café</title><item><title>Résumé</title><description>Déjà vu</description></item></channel></rss>"#;
        let (bytes, _, _) = encoding_rs::WINDOWS_1252.encode(xml);
        let (md, title) = convert(&bytes, &ConvertOptions::default()).unwrap();
        assert_eq!(title.as_deref(), Some("Café"));
        assert!(md.contains("## Résumé") && md.contains("Déjà vu"), "{md}");
    }

    #[test]
    fn big_feed_is_linear() {
        let entries =
            r#"<entry><title>E</title><content type="text">KEEP</content></entry>"#.repeat(20_000);
        let feed = format!("<feed><title>F</title>{entries}</feed>");
        let t = std::time::Instant::now();
        let (md, _) = convert(feed.as_bytes(), &ConvertOptions::default()).unwrap();
        assert_eq!(md.matches("KEEP").count(), 20_000);
        assert!(t.elapsed().as_secs() < 10, "{:?}", t.elapsed());
    }
}
