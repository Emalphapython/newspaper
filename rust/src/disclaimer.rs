//! A long financial disclosure can outscore the public article beside it.
use super::{access_marker, hidden, visible_heading};
use scraper::{ElementRef, Html};
use std::collections::HashSet;

const OPEN: &str = "This article (“Article”) has been prepared by ";

pub(super) fn strip(doc: &Html, text: &mut String, blocked: impl FnOnce() -> bool) {
    if reprint_only(doc, text) {
        *text = if blocked() {
            String::new()
        } else {
            adjacent_story(doc, text).unwrap_or_default()
        };
        return;
    }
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

// A licensing notice alone is not a successful parse. Match the whole
// instruction, optionally followed by one source URL. Even a single
// extra sentence could be real reporting about the publisher.
fn reprint_only(doc: &Html, text: &str) -> bool {
    let Some(instructions) = text.strip_prefix(
        "This copy is for your personal, non-commercial use only. Distribution and use of this material are governed by our Subscriber Agreement and by copyright law. For non-personal use or to order multiple copies, please contact ",
    ) else {
        return false;
    };
    static CONTACT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"\A[A-Za-z0-9 &'-]{1,64} Reprints at [0-9+-]{7,22} or visit www\.[a-zA-Z0-9.-]+\.[a-zA-Z]+\.\z",
        ).unwrap()
    });
    let Some((details, link)) = instructions.split_once("\n\n") else {
        return CONTACT.is_match(instructions);
    };
    // URLs and a following CJK sentence need not have a space between
    // them. The source link must occupy a distinct text node.
    CONTACT.is_match(details)
        && link.is_ascii()
        && !link.contains(char::is_whitespace)
        && url::Url::parse(link)
            .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
        && doc.root_element().text().any(|part| part.trim() == link)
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

// A long disclosure can beat a whole article on prose density. Only
// exclude a complete, recognized notice next to an explicit story body.
pub(super) fn competing_panel(panel: ElementRef) -> bool {
    fn excluded(e: ElementRef) -> bool {
        super::unrelated_detail(e) || super::embedded::conflicting_labels(e, "")
    }
    let has_story = panel.prev_siblings().filter_map(ElementRef::wrap).any(|e| {
        (super::article_body(e) || super::named(e, "article-body"))
            && !excluded(e)
            && !super::filtered_text(e, excluded).is_empty()
    });
    if !has_story {
        return false;
    }
    let text = panel
        .descendent_elements()
        .filter(|p| matches!(p.value().name(), "p" | "li" | "blockquote"))
        .map(|p| super::normalize(&p.text().collect::<String>()))
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    text.starts_with(OPEN)
        && text.ends_with("without our prior consent.")
        && financial_notice(&text)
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
    // A licensing panel can outscore a short sibling in the same article.
    // Do not rescore the entire page: that could promote a different story.
    if !notice.starts_with(OPEN) {
        let article = panel.parent().and_then(ElementRef::wrap)?;
        if !inside
            || story.value().name() != "div"
            || article.child_elements().count() != 2
            || doc
                .root_element()
                .descendants()
                .filter_map(ElementRef::wrap)
                .filter(|n| n.value().name() == "article")
                .nth(1)
                .is_some()
            || article.descendants().filter_map(ElementRef::wrap).any(|e| {
                !matches!(e.value().name(), "article" | "div" | "p")
                    || e.value().attrs().next().is_some()
            })
            || story.child_elements().any(|p| p.value().name() != "p")
            || story
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|n| crate::unrelated_detail(n) || crate::embedded::conflicting_region(n, ""))
        {
            return None;
        }
        let body = story
            .child_elements()
            .map(|p| visible_heading(p, &empty))
            .collect::<Vec<_>>()
            .join(
                "

",
            );
        return (body.chars().filter(|c| c.is_alphabetic()).nth(23).is_some()
            && body.ends_with(['.', '!', '?', '。', '！', '？'])
            && !body.contains("://")
            && !body.starts_with(OPEN)
            && !reprint_only(doc, &body))
        .then_some(body);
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
