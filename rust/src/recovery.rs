//! Reconnect earlier editorial blocks only when a later block in the same
//! container supplies an exact anchor in the selected article.
use super::{access_marker, hidden, hidden_control, normalize, related_paragraph};
use scraper::{ElementRef, Html, Selector};
use std::{collections::HashSet, sync::LazyLock};

fn paragraphs(e: ElementRef) -> Vec<String> {
    let segments = HashSet::new();
    // ego-tree descendants includes the element itself.
    if e.ancestors()
        .chain(e.descendants())
        .filter_map(ElementRef::wrap)
        .any(|n| {
            hidden_control(n)
                || super::sponsored_element(n)
                || access_marker(n)
                || hidden(n, true, &segments, false, false)
                || matches!(
                    n.value().name(),
                    "aside" | "nav" | "footer" | "form" | "script" | "style"
                )
        })
        || related_paragraph(e)
    {
        return vec![];
    }
    let mut text = String::new();
    for node in e.descendants() {
        if let Some(s) = node.value().as_text() {
            text.push_str(s);
        } else if node.value().as_element().is_some_and(|n| n.name() == "br") {
            text.push('\0');
        }
    }
    text.split('\0')
        .map(normalize)
        .filter(|s| !s.is_empty())
        .collect()
}

static LAYOUTS: LazyLock<Vec<(Selector, Selector, Selector)>> = LazyLock::new(|| {
    [
        (
            "#news-body",
            ".body-1 > p, .body-1 > h2, .body-2 > p, .body-2 > h2",
            ".body-3 > h2, .body-3 > p",
        ),
        (
            "main",
            ".PortalsOpenerContentPage-content .MuiTypography-h4",
            "section > p",
        ),
        (
            "article",
            ":scope > .article-body.mt-6 > p",
            ":scope > .article-body.mt-6 ~ .article-body > p",
        ),
        (
            ".article__standfirst",
            ".intro-block h1 .subhead",
            ".intro-block > p.intro",
        ),
        (
            ".free-layout-area",
            "h2:first-child + .wysiwyg > p",
            ".wysiwyg + h2 + .wysiwyg > p",
        ),
        (
            ".content_builder",
            ".content_wrapper .fs-large > p",
            ".content_wrapper ~ .content_wrapper .fs-large > p",
        ),
        (
            ".news-description-content",
            ":scope > p",
            ".table-wrapper td > p",
        ),
    ]
    .map(|(root, lead, anchor)| {
        (
            Selector::parse(root).unwrap(),
            Selector::parse(lead).unwrap(),
            Selector::parse(anchor).unwrap(),
        )
    })
    .into()
});

pub(super) fn restore(doc: &Html, body: &mut String) {
    for (roots, candidates, anchors) in LAYOUTS.iter() {
        for root in doc.select(roots) {
            let leads: HashSet<_> = root.select(candidates).map(|e| e.id()).collect();
            let opener = root.value().name() == "main";
            if leads.is_empty() || (opener && leads.len() != 1) {
                continue;
            }

            let Some((stop, at)) = root.select(anchors).find_map(|n| {
                let s = paragraphs(n).into_iter().next()?;
                if s.chars().count() < 12 {
                    return None;
                }
                body.find(&s).map(|pos| (n, pos))
            }) else {
                continue;
            };
            // The anchor need not match the lead selector. Stop in document
            // order before filtering down to the candidate nodes.
            let owner = |e: ElementRef| {
                e.ancestors()
                    .filter_map(ElementRef::wrap)
                    .find(|a| a.value().name() == "article")
                    .map(|a| a.id())
            };
            let article = owner(stop);
            let mut seen = HashSet::new();
            let chunks = root
                .descendants()
                .take_while(|n| n.id() != stop.id())
                .filter(|n| leads.contains(&n.id()))
                .filter_map(ElementRef::wrap)
                .filter(|e| owner(*e) == article)
                .flat_map(paragraphs)
                .filter(|s| {
                    !opener || (s.starts_with('„') && s.contains('“') && s.chars().count() >= 60)
                })
                .filter(|s| !body.contains(s) && seen.insert(s.clone()))
                .collect::<Vec<_>>();
            if !chunks.is_empty() && (at == 0 || body[..at].ends_with("\n\n")) {
                body.insert_str(at, &format!("{}\n\n", chunks.join("\n\n")));
                return;
            }
        }
    }
}
