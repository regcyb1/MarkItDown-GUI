//! Tiny XML reader for EPUB package files and RSS/Atom feeds: a flat list of
//! elements in document order, each with its attributes and direct text.
//! No DTDs or external entities are ever loaded.

use quick_xml::events::Event;
use quick_xml::Reader;

/// One element: local name (lower-case), attributes (local name, value), text.
#[derive(Debug, Default)]
pub(crate) struct Elem {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    /// Index of the parent element, if any.
    pub parent: Option<usize>,
    /// Byte range of the element's content (between its tags) in the source.
    pub inner: (usize, usize),
}

impl Elem {
    /// The element's raw content (child markup included), e.g. Atom XHTML bodies.
    pub fn inner<'a>(&self, xml: &'a str) -> &'a str {
        xml.get(self.inner.0..self.inner.1).unwrap_or("")
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Parse `xml` into elements. Errors are plain messages.
pub(crate) fn elements(xml: &str) -> Result<Vec<Elem>, String> {
    let mut reader = Reader::from_str(xml);
    let mut out: Vec<Elem> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let local = |raw: &[u8]| String::from_utf8_lossy(raw).to_ascii_lowercase();
    loop {
        let before = reader.buffer_position() as usize;
        let ev = reader.read_event().map_err(|e| e.to_string())?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let mut el = Elem {
                    name: local(e.local_name().as_ref()),
                    parent: stack.last().copied(),
                    ..Default::default()
                };
                for a in e.attributes().flatten() {
                    let v = a
                        .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                        .map_err(|e| e.to_string())?;
                    el.attrs
                        .push((local(a.key.local_name().as_ref()), v.into_owned()));
                }
                let here = reader.buffer_position() as usize;
                el.inner = (here, here);
                out.push(el);
                if matches!(ev, Event::Start(_)) {
                    stack.push(out.len() - 1);
                }
            }
            Event::End(_) => {
                if let Some(i) = stack.pop() {
                    out[i].inner.1 = before;
                }
            }
            Event::Text(t) => push_text(&mut out, &stack, &t.decode().map_err(|e| e.to_string())?),
            Event::CData(t) => push_text(&mut out, &stack, &String::from_utf8_lossy(&t)),
            Event::GeneralRef(r) => {
                let name = r.decode().map_err(|e| e.to_string())?;
                let s = quick_xml::escape::unescape(&format!("&{name};"))
                    .map(|c| c.into_owned())
                    .unwrap_or_default(); // unknown entity: drop it, never fetch it
                push_text(&mut out, &stack, &s);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

fn push_text(out: &mut [Elem], stack: &[usize], s: &str) {
    if let Some(&i) = stack.last() {
        out[i].text.push_str(s);
    }
}

/// XML bytes as text, honouring a BOM, then valid UTF-8, then the
/// `<?xml … encoding="…"?>` declaration; unknown labels fall back to lossy UTF-8.
pub(crate) fn decode(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    if let Some((enc, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return enc.decode_with_bom_removal(bytes).0;
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.into();
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]);
    let label = head
        .strip_prefix("<?xml")
        .and_then(|d| d.split("?>").next())
        .and_then(|d| d.split("encoding=").nth(1))
        .and_then(|r| r.trim_start_matches(['"', '\'']).split(['"', '\'']).next())
        .and_then(|l| encoding_rs::Encoding::for_label(l.trim().as_bytes()));
    match label {
        Some(enc) => enc.decode_without_bom_handling(bytes).0,
        None => String::from_utf8_lossy(bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_elements_with_text_attrs_and_entities() {
        let x = r#"<?xml version="1.0"?><!DOCTYPE x [<!ENTITY e SYSTEM "file:///etc/passwd">]>
<a:root xmlns:a="u"><item id="1">Fish &amp; chips &e;</item><b><![CDATA[<p>hi</p>]]></b><c/></a:root>"#;
        let e = elements(x).unwrap();
        let names: Vec<_> = e.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["root", "item", "b", "c"]);
        assert_eq!(e[1].attr("id"), Some("1"));
        assert_eq!(e[1].text, "Fish & chips "); // external entity never resolved
        assert_eq!(e[2].text, "<p>hi</p>");
        assert_eq!(e[3].parent, Some(0));
        assert_eq!(e[2].inner(x), "<![CDATA[<p>hi</p>]]>");
        assert_eq!(
            e[0].inner(x).len(),
            x.find("</a:root>").unwrap() - x.find("<item").unwrap()
        );
    }

    #[test]
    fn decode_honours_declaration_and_bom() {
        let (latin1, _, _) = encoding_rs::WINDOWS_1252
            .encode("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><a>Café</a>");
        assert!(decode(&latin1).contains("<a>Café</a>"));
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend("<a>é</a>".as_bytes());
        assert_eq!(decode(&bom), "<a>é</a>");
    }
}
