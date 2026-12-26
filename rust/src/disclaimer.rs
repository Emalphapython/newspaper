//! A long financial disclosure can outscore the public article beside it.
use super::{access_marker, hidden, visible_heading};
use scraper::{ElementRef, Html};
use std::collections::HashSet;

const OPEN: &str = "This article (“Article”) has been prepared by ";

pub(super) fn strip(doc: &Html, text: &mut String, blocked: impl FnOnce() -> bool) {
    if !text.ends_with("without our prior consent.") {
        return;
    }
    let Some(start) = text.rfind(OPEN) else {
        return;
    };
    let (story, notice) = text.split_at(start);
    if !(story.is_empty() || story.ends_with("\n\n")) || !financial_notice(notice) {
        return;
    }
    if !story.is_empty() {
        text.truncate(story.trim_end().len());
    } else if blocked() {
        text.clear();
    } else {
        *text = adjacent_story(doc, notice).unwrap_or_default();
    }
}

// Require a known opening, risk warning and copyright close. An unknown
// paragraph anywhere in the block could be reporting, so keep it all.
fn financial_notice(text: &str) -> bool {
    let Some((body, copyright)) = text.rsplit_once("\n\n") else {
        return false;
    };
    let mut rows = body.split("\n\n");
    rows.next()
        .is_some_and(|p| p.contains("general financial product advice."))
        && rows.next().is_some_and(|p| {
            p.starts_with("Any information/advice provided in this article is general in nature")
        })
        && copyright.starts_with("Copyright ")
        && copyright.contains("All Rights Reserved.")
        && rows.all(|p| {
            p.starts_with("There may be a Product Disclosure Statement")
                || p.contains("strongly recommends that you seek advice from a financial adviser")
                || p.starts_with("The information in this Article and on ")
                || p.starts_with("The information in this Article does not constitute an offer")
                || p.ends_with("does not issue, sell or deal in any financial products.")
                || p.starts_with("This Article may contain information on past performance")
                || p.starts_with("To the extent permitted by law, and excluding")
                || p.starts_with("Please also read our Terms & Conditions")
                || p.starts_with("Employees and/or associates of ")
                || p.starts_with("Some of the images/music that may be used")
                || p.contains(
                    "may have received, or be entitled to receive, financial consideration",
                )
        })
}

fn adjacent_story(doc: &Html, notice: &str) -> Option<String> {
    let empty = HashSet::new();
    let visible = |e| !hidden(e, false, &empty, false, false) && !access_marker(e);
    let first = notice.split("\n\n").next()?;
    let opening = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "p" && visible_heading(*e, &empty) == first)?;
    let panel = opening.parent().and_then(ElementRef::wrap)?;
    if panel.value().name() != "div" || panel.child_elements().next()? != opening {
        return None;
    }
    let inside = panel.parent().and_then(ElementRef::wrap)?.value().name() == "article";
    let mut siblings = [
        panel.prev_siblings().find_map(ElementRef::wrap),
        panel.next_siblings().find_map(ElementRef::wrap),
    ]
    .into_iter()
    .flatten()
    .filter(|e| e.value().name() == "article" || (inside && e.value().name() == "div"));
    let story = siblings.next()?;
    if siblings.next().is_some()
        || !visible(story)
        || !story.ancestors().filter_map(ElementRef::wrap).all(visible)
    {
        return None;
    }
    let paragraphs: Vec<_> = story
        .child_elements()
        .filter(|p| p.value().name() == "p" && visible(*p))
        .map(|p| visible_heading(p, &empty))
        .collect();
    (paragraphs
        .iter()
        .filter(|p| p.split_whitespace().count() >= 10)
        .count()
        >= 2
        && !paragraphs.iter().any(|p| p.starts_with(OPEN)))
    .then(|| paragraphs.join("\n\n"))
}
