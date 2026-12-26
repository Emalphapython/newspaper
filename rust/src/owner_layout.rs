//! Distinguish page furniture from the document it surrounds.
use super::{normalize, open_graph};
use scraper::ElementRef;

// An ad-placement identifier can label the entire document. Require a
// matching title and an independently corroborated, substantial summary.
pub(super) fn corroborated_summary(e: ElementRef) -> bool {
    if !e.value().classes().any(|c| c.ends_with("_content")) {
        return false;
    }
    let Some(root) = e.ancestors().filter_map(ElementRef::wrap).last() else {
        return false;
    };
    let (Some(title), Some(summary)) = (
        open_graph(root, "og:title"),
        open_graph(root, "og:description"),
    ) else {
        return false;
    };
    if summary.chars().nth(79).is_none() {
        return false;
    }
    let nodes = || e.descendants().filter_map(ElementRef::wrap);
    nodes().any(|h| {
        h.value().name() == "h1"
            && title.split(" - ").next() == Some(&normalize(&h.text().collect::<String>()))
    }) && nodes().any(|p| {
        p.value().classes().any(|c| c.ends_with("_summary_content"))
            && p.child_elements().next().is_none()
            && p.text().any(|t| t.trim() == summary)
    })
}

// CSS modules append a build hash. Confirm the section's function on
// every paragraph before suppressing a possible copyright news story.
pub(super) fn copyright_notice(e: ElementRef) -> bool {
    e.child_elements().next().is_some()
        && e.child_elements().all(|p| {
            p.value().name() == "p" && p.value().classes().any(|s| s.contains("_copyRight"))
        })
}

// Require evidence of the widget's function. In particular, ordinary
// FAQs and citations may form part of the author's own story.
pub(super) fn supplement(e: ElementRef, attrs: &super::VisibilityAttrs) -> bool {
    use super::named;
    let nodes = || e.descendants().filter_map(ElementRef::wrap);
    let links = || {
        nodes()
            .filter(|a| a.value().name() == "a" && a.attr("href").is_some())
            .nth(1)
            .is_some()
    };
    if attrs.faq_module && e.attr("data-config-topic").is_some() {
        return e.parent().and_then(ElementRef::wrap).is_some_and(|p| {
            p.prev_siblings()
                .filter_map(ElementRef::wrap)
                .any(|s| s.value().name() == "p" && s.text().any(|t| !t.trim().is_empty()))
        });
    }
    if attrs.id == Some("consent-modal") {
        return nodes().any(|n| matches!(n.value().name(), "input" | "button"));
    }
    match attrs.class {
        Some("recommend_news" | "recommend-news") => links(),
        Some("bottom-wrapper") => links() && e.text().any(|t| t.contains("Copyright ©")),
        Some(c) if c.ends_with(" aside") => named(e, "hidden--phone") && links(),
        Some(c) if c.ends_with("references") && named(e, "references") => {
            e.child_elements()
                .any(|n| n.value().name() == "ol" && named(n, "references-list"))
                && e.prev_siblings()
                    .filter_map(ElementRef::wrap)
                    .any(|s| named(s, "abstract") && s.text().any(|t| !t.trim().is_empty()))
        }
        _ => false,
    }
}
