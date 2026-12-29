use crate::normalize;
use scraper::{ElementRef, Html};
use serde_json::Value;

/// Extract the stored body or declared article section from an authorized HTML archive.
///
/// This opt-in reader may return text marked as subscriber-only. It never fetches
/// data. The caller supplies the expected article title. The result may omit a
/// public introduction or overlap it, so do not concatenate it blindly.
/// Missing or ambiguous article identity or body yields `None`.
pub fn archived_body(html: &str, title: &str) -> Option<String> {
    let title = normalize(title);
    if title.is_empty() {
        return None;
    }
    let doc = Html::parse_document(html);
    let mut article = None;
    for script in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|s| {
            s.value().name() == "script"
                && s.attr("src").is_none()
                && s.attr("type")
                    .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/ld+json"))
                && !s
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|a| a.value().name() == "template")
        })
    {
        let Some(raw) = script.text().next().filter(|s| s.len() <= 256 * 1024) else {
            continue;
        };
        let Ok(root) = serde_json::from_str::<Value>(raw) else {
            continue;
        };
        for item in root
            .as_array()
            .or_else(|| root["@graph"].as_array())
            .map_or(std::slice::from_ref(&root), Vec::as_slice)
        {
            let is_article = |v: &Value| {
                matches!(
                    v.as_str(),
                    Some("NewsArticle" | "ReportageNewsArticle" | "Article")
                )
            };
            let kind = &item["@type"];
            if (is_article(kind)
                || kind
                    .as_array()
                    .is_some_and(|types| types.iter().any(is_article)))
                && item["headline"]
                    .as_str()
                    .is_some_and(|h| normalize(h) == title)
            {
                if article.is_some() {
                    return None;
                }
                article = Some(item.clone());
            }
        }
    }
    let article = article?;
    if let Some(body) = article["articleBody"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
    {
        return Some(normalize(body));
    }
    let part = &article["hasPart"];
    if part["@type"] != "WebPageElement" || article["isAccessibleForFree"] != false {
        return None;
    }
    let selector = part["cssSelector"].as_str()?.trim();
    // Never run arbitrary selectors. A malformed class list requires an
    // independent article-lock marker and an exact final class token.
    let class = selector.strip_prefix('.');
    let token = class.or_else(|| selector.split_ascii_whitespace().next_back())?;
    let simple = |word: &str| {
        !word.is_empty()
            && word
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    };
    if !simple(token) || (class.is_none() && !selector.split_ascii_whitespace().all(simple)) {
        return None;
    }
    let mut candidates =
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| {
                matches!(e.value().name(), "div" | "section" | "article")
                    && (class.is_some()
                        || (selector.contains(' ') && e.attr("id") == Some("articleLock")))
                    && e.value().classes().any(|c| c == token)
                    && !e.ancestors().filter_map(ElementRef::wrap).any(|a| {
                        matches!(a.value().name(), "aside" | "template" | "nav" | "footer")
                    })
            })
            // Count ambiguous sections before discarding short ones.
            .filter(|e| e.text().any(|t| !t.trim().is_empty()));
    let Some(result) = candidates.next() else {
        return if part["isAccessibleForFree"] == false {
            stored_copy(&doc, &title)
        } else {
            None
        };
    };
    if candidates.next().is_some() {
        return None;
    }
    let owner = std::iter::once(result)
        .chain(result.ancestors().filter_map(ElementRef::wrap))
        .find(|a| a.value().name() == "article")
        .unwrap_or(result);
    if owner
        .descendants()
        .filter_map(ElementRef::wrap)
        .any(|a| a.value().name() == "h1" && normalize(&a.text().collect::<String>()) != title)
    {
        return None;
    }
    section(result).or_else(|| {
        // A declared section can wrap the article itself. Require a single
        // story and its own corroborating heading before crossing that boundary.
        let mut stories = result
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| e.value().name() == "article");
        let story = stories.next()?;
        if stories.next().is_some()
            || story
                .ancestors()
                .take_while(|n| n.id() != result.id())
                .filter_map(ElementRef::wrap)
                .any(|e| !matches!(e.value().name(), "div" | "section"))
            || !story.descendants().filter_map(ElementRef::wrap).any(|h| {
                h.value().name() == "h1" && normalize(&h.text().collect::<String>()) == title
            })
        {
            return None;
        }
        section(story)
    })
}

fn section(container: ElementRef) -> Option<String> {
    let mut lines = Vec::new();
    let mut paragraphs = 0;
    for p in container
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|p| matches!(p.value().name(), "p" | "h2" | "h3" | "blockquote"))
    {
        let direct = p.parent().is_some_and(|n| n.id() == container.id());
        let preview = p.value().name() == "p" && in_preview(p, container);
        if !(direct || preview || pull_quote(p, container))
            || p.descendants().filter_map(ElementRef::wrap).any(|e| {
                matches!(
                    e.value().name(),
                    "script" | "style" | "template" | "button" | "form"
                )
            })
        {
            continue;
        }
        let line = normalize(&p.text().collect::<String>());
        if !line.is_empty() {
            paragraphs += usize::from(p.value().name() == "p");
            lines.push(line);
        }
    }
    (paragraphs >= 2).then(|| lines.join("\n\n"))
}

// A single editorial quote may be wrapped for styling. It cannot establish
// article identity or replace either of the two required prose paragraphs.
fn pull_quote(p: ElementRef, container: ElementRef) -> bool {
    if !matches!(p.value().name(), "blockquote" | "h2" | "h3") {
        return false;
    }
    let Some(wrapper) = p.parent().and_then(ElementRef::wrap) else {
        return false;
    };
    if !matches!(wrapper.value().name(), "div" | "section")
        || wrapper.parent().is_none_or(|n| n.id() != container.id())
        || wrapper.child_elements().nth(1).is_some()
        || [wrapper, p]
            .into_iter()
            .any(|e| super::hidden(e, true, &Default::default(), false, false))
        || p.descendants()
            .filter_map(ElementRef::wrap)
            .any(|e| e.value().name() == "a")
    {
        return false;
    }
    let text = normalize(&p.text().collect::<String>());
    p.value().name() == "blockquote" || text.starts_with(['“', '«', '"', '「', '‘'])
}

// Only accept the preview wrapper within this exact declared section.
// An unrelated card or an aside inside the wrapper is not story content.
fn in_preview(p: ElementRef, container: ElementRef) -> bool {
    let mut preview = false;
    for a in p.ancestors().take(10).filter_map(ElementRef::wrap) {
        if a.id() == container.id() {
            return preview;
        }
        if !matches!(a.value().name(), "div" | "span" | "section") {
            return false;
        }
        preview |= a
            .value()
            .classes()
            .any(|class| class.split('-').next() == Some("bodyPreviewCut"));
    }
    false
}

// A saved document may include a plain-text reader copy, even when
// the declared section is absent. Require the full public introduction.
fn stored_copy(doc: &Html, title: &str) -> Option<String> {
    let mut copies =
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| {
                e.value().name() == "div"
                    && e.value().classes().any(|c| c == "hidden")
                    && e.value().classes().any(|c| c.ends_with("-article-content"))
                    && e.child_elements().next().is_none()
                    && !e.ancestors().filter_map(ElementRef::wrap).any(|a| {
                        matches!(a.value().name(), "aside" | "template" | "nav" | "footer")
                    })
            });
    let candidate = copies.next()?;
    if copies.next().is_some() {
        return None;
    }
    let visible = super::parse_document(doc, "", "", &Default::default(), false);
    if normalize(&visible.title) != title
        || visible
            .text
            .lines()
            .filter(|l| l.chars().nth(79).is_some())
            .nth(1)
            .is_none()
    {
        return None;
    }
    let full = normalize(&candidate.text().collect::<String>());
    let lead = normalize(&visible.text);
    full.strip_prefix(&lead)
        .is_some_and(|rest| rest.starts_with(' ') && rest.chars().nth(79).is_some())
        .then_some(full)
}
