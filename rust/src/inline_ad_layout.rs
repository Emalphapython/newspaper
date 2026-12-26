//! A placement scope around an article can contain both reporting and ad slots.
use super::{named, open_graph, NOISE};
use scraper::ElementRef;

pub(super) fn editorial(e: ElementRef, token: &str) -> bool {
    if e.value().name() == "div" {
        return article_grid(e, token);
    }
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

// Both the grid and its center column carry an ad placement name.
// Ignore only these two tokens. Side slots and nested ads are still filtered.
fn article_grid(e: ElementRef, token: &str) -> bool {
    let (grid, prefix) = if let Some(prefix) = token.strip_suffix("-pre-ad-layout") {
        (e, prefix)
    } else if let Some(prefix) = token.strip_suffix("-pre-ad-center") {
        let Some(parent) = e.parent().and_then(ElementRef::wrap) else {
            return false;
        };
        (parent, prefix)
    } else {
        return false;
    };
    if prefix.is_empty()
        || NOISE.is_match(prefix)
        || !grid
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.value().name() == "article")
        || !named(grid, &format!("{prefix}-post-article-grid"))
    {
        return false;
    }
    let mut columns = grid.child_elements();
    let (Some(left), Some(center), Some(right), None) = (
        columns.next(),
        columns.next(),
        columns.next(),
        columns.next(),
    ) else {
        return false;
    };
    (e == grid || e == center)
        && left.value().name() == "aside"
        && named(right, &format!("{prefix}-side-ad"))
        && named(center, &format!("{prefix}-pre-ad-center"))
        && center.child_elements().take(8).any(|inner| {
            inner.value().name() == "div"
                && named(inner, &format!("{prefix}-article-inner"))
                && inner.child_elements().take(8).any(|body| {
                    named(body, &format!("{prefix}-article-body"))
                        && body
                            .child_elements()
                            .take(16)
                            .filter(|p| p.value().name() == "p")
                            .nth(1)
                            .is_some()
                })
        })
}
