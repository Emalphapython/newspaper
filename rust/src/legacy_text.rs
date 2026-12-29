//! Some callers decode a legacy response as UTF-8 and escape undecodable
//! bytes. The rest of the input can still contain valid but unintended
//! UTF-8. Do not guess a charset or unescape arbitrary JavaScript.
use encoding_rs::{Encoding, UTF_8};
use scraper::{ElementRef, Html};

fn declaration(head: ElementRef) -> Option<&'static Encoding> {
    let mut found = None;
    let mut record = |label: &str| {
        let encoding = Encoding::for_label_no_replacement(label.trim().as_bytes())?;
        if encoding == UTF_8
            || encoding.is_single_byte()
            || !encoding.is_ascii_compatible()
            || found.is_some_and(|prior| prior != encoding)
        {
            return None;
        }
        found = Some(encoding);
        Some(())
    };
    for meta in head.child_elements().filter(|n| n.value().name() == "meta") {
        if let Some(label) = meta.attr("charset") {
            record(label)?;
        }
        if meta
            .attr("http-equiv")
            .is_some_and(|v| v.eq_ignore_ascii_case("content-type"))
        {
            let mut items = meta.attr("content")?.split(';');
            if !items.next()?.trim().eq_ignore_ascii_case("text/html") {
                return None;
            }
            for part in items {
                let (name, value) = part.split_once('=')?;
                if name.trim().eq_ignore_ascii_case("charset") {
                    let value = value.trim();
                    let label = match value.as_bytes().first()? {
                        b'\'' => value.strip_prefix('\'')?.strip_suffix('\'')?,
                        b'"' => value.strip_prefix('"')?.strip_suffix('"')?,
                        _ => value,
                    };
                    record(label)?;
                }
            }
        }
    }
    found
}

fn original_bytes(html: &str) -> Option<Vec<u8>> {
    let mut pieces = html.split("\\x");
    let mut raw = Vec::with_capacity(html.len());
    raw.extend_from_slice(pieces.next()?.as_bytes());
    let mut count = 0;
    for part in pieces {
        let digits = part.get(..2)?;
        if raw.last() == Some(&b'\\')
            || !digits.bytes().all(|b| matches!(b, b'0'..=b'9'|b'a'..=b'f'))
        {
            return None;
        }
        let byte = u8::from_str_radix(digits, 16).ok()?;
        if byte.is_ascii() {
            return None;
        }
        raw.push(byte);
        raw.extend_from_slice(&part.as_bytes()[2..]);
        count += 1;
    }
    // Only repair multibyte runs. Some web decoders accept an isolated
    // high byte (for example 0x80 as a euro sign in GBK). That is also
    // consistent with single-byte data or an isolated code example.
    if count < 8 || raw.split(u8::is_ascii).any(|run| run.len() == 1) {
        return None;
    }
    // Every untouched slice is valid UTF-8. If any escape joined another
    // to form valid UTF-8, the input could not come from backslashreplace.
    (raw.utf8_chunks().map(|c| c.invalid().len()).sum::<usize>() == count).then_some(raw)
}

pub(super) fn recover(doc: &Html, html: &str) -> Option<String> {
    fn damaged(n: ElementRef) -> bool {
        // A manual can quote literal escapes in both title and prose.
        // Require at least four escapes dominating each affected field.
        n.children().filter_map(|c| c.value().as_text()).any(|s| {
            let count = s.matches("\\x").count();
            count >= 4 && count * 4 > s.len() / 2
        })
    }

    let head = doc
        .root_element()
        .child_elements()
        .find(|e| e.value().name() == "head")?;
    let mut titles = head
        .child_elements()
        .filter(|n| n.value().name() == "title");
    if !damaged(titles.next()?) || titles.next().is_some() {
        return None;
    }
    let encoding = declaration(head)?;
    // Require corroboration in prose. An isolated example or a script
    // containing escapes in an otherwise readable story is insufficient.
    let prose = |n: ElementRef| {
        matches!(
            n.value().name(),
            "p" | "article" | "div" | "section" | "blockquote"
        ) && damaged(n)
            && !std::iter::once(n)
                .chain(n.ancestors().filter_map(ElementRef::wrap))
                .any(|e| {
                    super::hidden_control(e)
                        || matches!(
                            e.value().name(),
                            "code" | "pre" | "template" | "noscript" | "nav" | "aside"
                        )
                })
    };
    if !doc.root_element().descendent_elements().any(prose) {
        return None;
    }
    let raw = original_bytes(html)?;
    let text = encoding.decode_without_bom_handling_and_without_replacement(&raw)?;
    // Some legacy encodings can consume ASCII as a trail byte. Require
    // unchanged markup, punctuation and control bytes, and a lossless
    // round trip through the declared encoding.
    if !raw
        .iter()
        .copied()
        .filter(u8::is_ascii)
        .eq(text.bytes().filter(u8::is_ascii))
    {
        return None;
    }
    let (encoded, _, replaced) = encoding.encode(&text);
    if replaced || encoded != raw {
        return None;
    }
    Some(text.into_owned())
}
