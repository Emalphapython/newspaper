//! Recover spaces erased from a flattened structured story using the
//! existing stream parser's visible, ordered paragraphs.
use super::{hidden, normalize, owner_layout, stream};
use ego_tree::iter::Edge;
use scraper::{ElementRef, Html};

pub(super) fn restore(
    doc: &Html,
    html: &str,
    url: &str,
    language: &str,
    flattened: &str,
) -> Option<String> {
    if flattened.contains(char::is_whitespace) {
        return None;
    }
    let mut columns = doc.root_element().descendent_elements().filter(|e| {
        e.value().name() == "main"
            && e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|a| a.value().name() == "article")
            && e.child_elements()
                .filter(|n| n.value().name() == "section")
                .nth(1)
                .is_some()
    });
    let column = columns.next().filter(|_| columns.next().is_none());
    // Short summaries already have a stream fallback. Only inspect a
    // short structured body here if it has a matching field layout.
    let long = flattened.chars().nth(700).is_some();
    if column.is_none() && !long {
        return None;
    }
    let (_, story) = stream::extract(doc, html, url, language, "")?;
    if let Some(lines) = column.and_then(|e| sections(doc, e, url, flattened)) {
        return Some(lines);
    }
    if !long {
        return None;
    }
    let mut remaining = flattened;
    let mut matched = Vec::new();
    // An intervening image caption may be absent from the structured story.
    // Only copy whole paragraphs, and require all non-space characters of
    // the original, including case, punctuation and numbers, in order.
    for paragraph in story.split("\n\n") {
        let compact = paragraph.split_whitespace().collect::<String>();
        if let Some(rest) = remaining.strip_prefix(&compact) {
            if !compact.is_empty() {
                matched.push(paragraph);
                remaining = rest;
            }
        }
    }
    (remaining.is_empty() && matched.len() >= 2).then(|| matched.join("\n\n"))
}

// Short fields can be missing from the scored story, and inline
// formatting can make a single decimal look like two words. Prefer
// authored text across complete, consecutive sections of this article.
fn sections(doc: &Html, column: ElementRef, url: &str, flattened: &str) -> Option<String> {
    let segments = stream::completed_segments(doc, &mut Default::default());
    let blocked = |e: ElementRef| {
        if e.attr("id").is_some_and(|id| segments.contains(id)) {
            e.value()
                .attrs()
                .any(|(k, _)| !matches!(k, "id" | "hidden"))
        } else {
            hidden(e, true, &segments, false, false) || owner_layout::article_conflict(e, url)
        }
    };
    if !column
        .ancestors()
        .filter_map(ElementRef::wrap)
        .any(|n| n.attr("id").is_some_and(|id| segments.contains(id)))
        || std::iter::once(column)
            .chain(column.ancestors().filter_map(ElementRef::wrap))
            .any(blocked)
    {
        return None;
    }
    // Only block boundaries split rows. Emphasis around a fractional
    // digit is transparent, even when the scorer padded that element.
    let mut lines = Vec::new();
    let mut row = String::new();
    for section in column
        .child_elements()
        .filter(|n| n.value().name() == "section")
    {
        for edge in section.traverse() {
            let (n, open) = match edge {
                Edge::Open(n) => (n, true),
                Edge::Close(n) => (n, false),
            };
            if let Some(e) = ElementRef::wrap(n) {
                if open && blocked(e) {
                    return None;
                }
                if super::heading_tag(e.value().name())
                    || matches!(
                        e.value().name(),
                        "section"
                            | "p"
                            | "li"
                            | "br"
                            | "div"
                            | "th"
                            | "td"
                            | "dt"
                            | "dd"
                            | "blockquote"
                    )
                {
                    if !row.trim().is_empty() {
                        lines.push(normalize(&row));
                    }
                    row.clear();
                }
            } else if open {
                if let Some(t) = n.value().as_text() {
                    row.push_str(t);
                }
            }
        }
    }
    (lines.len() >= 2
        && lines
            .iter()
            .flat_map(|line| line.split_whitespace().flat_map(str::chars))
            .eq(flattened.chars()))
    .then(|| lines.join("\n\n"))
}
