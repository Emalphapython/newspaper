//! Some reports consist entirely of captioned slides. Require a headline
//! in the same gallery and an image in each slide before joining captions.
use super::{access_marker, hidden_control, id_or_class, named, normalize, RESTRICTED};
use scraper::{ElementRef, Html};
use std::collections::HashSet;

fn blocked(n: ElementRef) -> bool {
    hidden_control(n)
        || access_marker(n)
        || id_or_class(n).any(|c| RESTRICTED.is_match(c))
        || matches!(
            n.value().name(),
            "aside" | "footer" | "nav" | "dialog" | "template" | "a" | "form"
        )
}

// The caller has validated that the only element children are plain paragraphs.
// Coalesce text around comments, but never run it into a paragraph.
fn caption_text(e: ElementRef) -> String {
    let mut parts = Vec::new();
    let mut direct = String::new();
    for child in e.children() {
        if let Some(text) = child.value().as_text() {
            direct.push_str(text);
        } else if let Some(paragraph) = ElementRef::wrap(child) {
            parts.push(normalize(&direct));
            direct.clear();
            parts.push(normalize(&paragraph.text().collect::<String>()));
        }
    }
    parts.push(normalize(&direct));
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}

pub(super) fn body(doc: &Html, title: &str, current: &str) -> Option<String> {
    if title.is_empty() {
        return None;
    }
    let mut captions = Vec::new();
    let mut seen = HashSet::new();
    let mut root = None;
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
    {
        let gallery = e
            .value()
            .classes()
            .any(|c| c.ends_with("gallery-item__content"));
        let numbered = named(e, "caption-img-detail");
        let detail = named(e, "news-detail-caption");
        if !(gallery || numbered || detail)
            || e.child_elements().any(|c| {
                c.value().name() != "p" || c.child_elements().next().is_some() || blocked(c)
            })
        {
            continue;
        }
        let text = caption_text(e);
        if text.chars().nth(29).is_none()
            || text.len() > 3000
            || !text.contains(['.', '。', '!', '?'])
        {
            continue;
        }
        let ancestors = || e.ancestors().filter_map(ElementRef::wrap);
        if blocked(e) || ancestors().any(blocked) {
            continue;
        }
        let Some(container) = ancestors().find(|n| {
            if gallery {
                n.value()
                    .classes()
                    .any(|c| c == "gallery" || c.ends_with("-gallery"))
            } else {
                n.value().name() == "section"
            }
        }) else {
            continue;
        };
        if gallery
            && !ancestors().any(|n| {
                n.value().name() == "body"
                    && n.value().classes().any(|c| c.ends_with("article-gallery"))
            })
        {
            continue;
        }
        let slide = if gallery {
            ancestors()
                .nth(1)
                .filter(|n| n.value().classes().any(|c| c.ends_with("gallery-item")))
        } else if numbered {
            ancestors().next().filter(|n| {
                named(*n, "slide")
                    && n.attr("data-index")
                        .is_some_and(|s| s.parse::<usize>().is_ok())
            })
        } else {
            Some(container)
        };
        if !slide.is_some_and(|s| {
            s.descendants()
                .filter_map(ElementRef::wrap)
                .any(|n| n.value().name() == "img")
        }) {
            continue;
        }
        if root.is_none() {
            if !container
                .descendants()
                .filter_map(ElementRef::wrap)
                .any(|n| {
                    n.value().name() == "h1"
                        && !blocked(n)
                        && normalize(&n.text().collect::<String>()) == title
                })
            {
                continue;
            }
            root = Some(container.id());
        }
        if root != Some(container.id()) {
            return None;
        }
        if seen.insert(text.clone()) {
            captions.push(text);
        }
    }
    if !current.is_empty() && !seen.contains(current) {
        return None;
    }
    let body = captions.join("\n\n");
    (body.chars().nth(59).is_some()).then_some(body)
}
