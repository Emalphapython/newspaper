//! Recover spaces erased from a flattened structured story using the
//! existing stream parser's visible, ordered paragraphs.
use super::stream;
use scraper::Html;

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
    let (_, story) = stream::extract(doc, html, url, language, "")?;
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
