//! A placement scope around an article can contain both reporting and ad slots.
use super::open_graph;
use scraper::ElementRef;

pub(super) fn editorial(e: ElementRef, token: &str) -> bool {
    if !matches!(
        token,
        "article_inline_ad_target"
            | "article-inline-ad-target"
            | "story_inline_ad_target"
            | "story-inline-ad-target"
    ) || e.value().name() != "section"
        || !e
            .ancestors()
            .take(3)
            .filter_map(ElementRef::wrap)
            .any(|a| a.value().name() == "article")
    {
        return false;
    }
    let Some(root) = e.ancestors().filter_map(ElementRef::wrap).last() else {
        return false;
    };
    let Some(summary) = open_graph(root, "og:description") else {
        return false;
    };
    if summary.chars().nth(39).is_none() {
        return false;
    }
    // Require a matching introductory paragraph and separate reporting.
    let Some(lead) = e
        .descendants()
        .take(12)
        .filter_map(ElementRef::wrap)
        .find(|p| p.value().name() == "p")
    else {
        return false;
    };
    lead.text().any(|s| s.trim() == summary.trim())
        && e.child_elements().take(32).any(|p| {
            p.value().name() == "p"
                && p.id() != lead.id()
                && p.text().flat_map(str::chars).nth(39).is_some()
        })
}
