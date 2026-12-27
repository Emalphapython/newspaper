//! A placement scope around an article can contain both reporting and ad slots.
use super::{named, open_graph, NOISE};
use scraper::ElementRef;

pub(super) fn editorial(e: ElementRef, token: &str) -> bool {
    if e.value().name() == "div" {
        return article_grid(e, token) || story_column(e, token);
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

// An ad placement class can label a whole story column. Require the
// publisher's own summary in the lead and separate reporting beneath it.
// Other class tokens, nested slots and visibility are still checked.
fn story_column(e: ElementRef, token: &str) -> bool {
    if !token.contains("ad") {
        return false;
    }
    let mut placement = false;
    for word in token.split(['-', '_']) {
        match word {
            "ad" | "ads" => placement = true,
            _ if NOISE.is_match(word) => return false,
            _ => (),
        }
    }
    if !placement {
        return false;
    }
    let mut nodes = e.descendent_elements();
    let Some(lead) = nodes
        .by_ref()
        .take(32)
        .find(|n| matches!(n.value().name(), "h2" | "p"))
    else {
        return false;
    };
    let Some(root) = e.ancestors().filter_map(ElementRef::wrap).last() else {
        return false;
    };
    let Some(summary) = open_graph(root, "og:description") else {
        return false;
    };
    let excluded = |n: ElementRef<'_>| {
        super::hidden_control(n)
            || super::embedded::conflicting_region(n, "")
            || n.value().name() == "template"
    };
    let key = |s: &str| super::normalize(s).replace(['“', '”'], "\"");
    if summary.chars().nth(39).is_none()
        || open_graph(root, "og:type") != Some("article")
        || key(&super::filtered_text(lead, excluded)) != key(summary)
    {
        return false;
    }
    // The enclosing article must actually own the matched lead.
    for node in std::iter::once(lead).chain(lead.ancestors().filter_map(ElementRef::wrap)) {
        if excluded(node) {
            return false;
        }
        if node.value().name() == "article" {
            return e.ancestors().any(|a| a.id() == node.id())
                && nodes
                    .filter(|n| {
                        n.value().name() == "p" && n.text().flat_map(str::chars).nth(39).is_some()
                    })
                    .nth(1)
                    .is_some()
                && super::article_access(e, None) != Some(false);
        }
    }
    false
}
