//! Native title, body and publication metadata extraction.
mod ad_blocks;
mod anchored_lines;
mod application_state;
mod archive;
mod article_details;
pub mod article_links;
pub mod article_response;
pub use article_response::{parse_response, parse_with_cache};
mod body_placement;
mod collections_report;
mod dated_rows;
mod decks;
pub use archive::archived_body;
mod competing_panels;
pub mod date;
mod disclaimer;
mod editorial_panels;
mod embedded;
mod fusion_story;
mod industry_body;
mod inline;
mod inline_ad_layout;
mod layout_recovery;
mod legacy_text;
mod markers;
mod non_story;
mod nuxt_state;
mod owner_layout;
mod panel_displacement;
mod photo_reports;
mod price_rows;
mod public_previews;
mod quote_header;
mod reading;
mod recovery;
mod render_hint;
pub use render_hint::{diagnose, should_render, RenderDecision};
mod report_faq;
mod report_figures;
mod report_outline;
mod responsive;
mod split_report;
mod staged_article;
mod story_focus;
mod story_notes;
mod stream;
mod stream_spacing;
mod video_synopsis;
use embedded::{published_post, structured_body};
use inline::InlineText;
use stream::streamed_body;

use ego_tree::{iter::Edge, NodeId};
use regex::Regex;
use scraper::{node::Node, ElementRef, Html};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, OnceLock};

include!(concat!(env!("OUT_DIR"), "/languages.rs"));
type Words = HashSet<&'static str>;
static WORDS: LazyLock<Vec<OnceLock<Words>>> =
    LazyLock::new(|| LANGUAGES.iter().map(|_| OnceLock::new()).collect());
fn stopwords(lang: &str) -> &'static Words {
    let i = LANGUAGES
        .iter()
        .position(|(code, _)| *code == lang)
        .unwrap_or_else(|| {
            LANGUAGES
                .iter()
                .position(|(code, _)| *code == "en")
                .unwrap()
        });
    WORDS[i].get_or_init(|| LANGUAGES[i].1.lines().map(str::trim).collect())
}

#[derive(Debug, Default)]
pub struct Article {
    pub title: String,
    pub text: String,
    pub dates: Vec<String>,
    /// ISO 8601, with a numeric offset when supplied.
    pub publish_date: Option<String>,
    /// Language requested for extraction, or the detected language with English fallback.
    pub language: String,
    /// Supported language declared by the page, independent of caller overrides.
    pub meta_lang: Option<String>,
}

const DATES: &[(&str, &str, &str)] = &[
    ("property", "rnews:datePublished", "content"),
    ("property", "article:published_time", "content"),
    ("name", "OriginalPublicationDate", "content"),
    ("itemprop", "datePublished", "datetime"),
    ("property", "og:published_time", "content"),
    ("name", "article_date_original", "content"),
    ("name", "publication_date", "content"),
    ("name", "sailthru.date", "content"),
    ("name", "PublishDate", "content"),
    ("pubdate", "pubdate", "datetime"),
    ("name", "publish_date", "content"),
];

fn normalize(s: &str) -> String {
    let mut normalized = String::with_capacity(s.len());
    for word in s.split_whitespace() {
        if !normalized.is_empty() {
            normalized.push(' ');
        }
        normalized.push_str(word);
    }
    normalized
}
fn title_key(s: &str) -> String {
    s.chars()
        .filter(|c| (c.is_alphanumeric() && !matches!(*c, '\u{64b}'..='\u{65f}')) || *c == ' ')
        .flat_map(char::to_lowercase)
        .collect()
}
fn headline(title: &str, h1: &str, og: &str) -> String {
    if title.is_empty() {
        return if h1.is_empty() { og } else { h1 }.into();
    }
    // Only undo a second escape when the visible heading confirms it.
    if title == og && title.contains("&amp;") && title.replace("&amp;", "&") == h1 {
        return h1.into();
    }
    // An overline and its headline may be separate spans without a visible
    // separator. Keep the publisher's colon when both titles confirm it.
    if h1 != og && !h1.is_empty() {
        if let Some((lead, rest)) = og.split_once(": ") {
            if !lead.is_empty() && !rest.is_empty() {
                let split_heading =
                    h1.strip_prefix(lead).and_then(|s| s.strip_prefix(' ')) == Some(rest);
                let compressed_title = title
                    .strip_prefix(lead)
                    .and_then(|s| s.strip_prefix(':'))
                    .filter(|s| !s.starts_with(char::is_whitespace))
                    .and_then(|s| s.split_once(" - "))
                    .is_some_and(|(text, _)| text.split_whitespace().eq(rest.split_whitespace()));
                if (split_heading && title.strip_prefix(og).is_some_and(|s| s.starts_with(" - ")))
                    || (compressed_title && h1.split_whitespace().eq(og.split_whitespace()))
                {
                    return og.into();
                }
            }
        }
    }
    let (t, h, g) = (title_key(title), title_key(h1), title_key(og));
    // A title clipped mid-word can have a complete headline in both the
    // visible heading and social metadata, despite different space counts.
    if title
        .strip_suffix("...")
        .or_else(|| title.strip_suffix('…'))
        .is_some_and(|prefix| {
            prefix.split_whitespace().nth(2).is_some()
                && h1
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with(char::is_alphanumeric))
                && h1.split_whitespace().eq(og.split_whitespace())
        })
    {
        return h1.into();
    }
    // A bracketed series name can appear only in the metadata. Require the
    // rest to match the heading exactly and preserve tickers and numbers.
    if og.starts_with('[')
        && og.split_once(']').is_some_and(|(label, rest)| {
            !label[1..].is_empty()
                && label[1..]
                    .chars()
                    .all(|c| c.is_alphabetic() && !c.is_ascii())
                && rest == h1
                && h1.split_whitespace().nth(2).is_some()
        })
        && title.strip_prefix(og).is_some_and(|s| s.starts_with(" - "))
    {
        return h1.into();
    }
    // A publisher may truncate the document headline before its brand.
    // Require both the visible and social headlines to complete that prefix.
    if !h.is_empty()
        && h != g
        && h1.split_whitespace().eq(og.split_whitespace())
        && title.split_once(" | ").is_some_and(|(s, _)| {
            s.strip_suffix("...")
                .or_else(|| s.strip_suffix('…'))
                .is_some_and(|lead| lead.chars().nth(11).is_some() && h1.starts_with(lead))
        })
    {
        return h1.into();
    }
    if title == h1
        || (!h.is_empty()
            && (h == g
                || (!g.is_empty()
                    && t.contains(&h)
                    && t.contains(&g)
                    && h1.chars().count() > og.chars().count())))
    {
        return h1.into();
    }
    // Some publishers escape quotes twice in OG metadata. Use the visible
    // spelling only when it matches the whole first breadcrumb.
    if og.contains("&quot;") {
        if let Some((lead, _)) = title.split_once(" < ") {
            if lead == og.replace("&quot;", "\"") {
                return lead.into();
            }
        }
    }
    // Breadcrumbs may separate the headline from the identical publisher
    // suffix in the document title. Keep only the corroborated OG version.
    if !h.is_empty()
        && title.strip_prefix(h1).is_some_and(|rest| {
            rest.starts_with(" < ")
                && og
                    .strip_prefix(h1)
                    .is_some_and(|suffix| suffix.starts_with(" - ") && rest.ends_with(suffix))
        })
    {
        return og.into();
    }
    // The document and OG titles may stop at successive word boundaries.
    if og.chars().nth(31).is_some()
        && h1
            .strip_prefix(og)
            .is_some_and(|rest| rest.starts_with(' '))
        && (title
            .strip_prefix(og)
            .is_some_and(|rest| rest.starts_with(" | "))
            || title.split_once(" | ").is_some_and(|(lead, _)| {
                lead.chars().nth(31).is_some()
                    && og
                        .strip_prefix(lead)
                        .is_some_and(|rest| rest.starts_with(' '))
            }))
    {
        return h1.into();
    }
    if !g.is_empty() && g != t && t.starts_with(&g) {
        // Both metadata fields may omit a phrase inside the visible headline.
        // Require at least two unchanged words on each side of the insertion.
        if title.strip_prefix(og).is_some_and(|s| s.starts_with(" | "))
            && h1.len() > og.len()
            && og.chars().nth(31).is_some()
        {
            let prefix = og
                .split(' ')
                .zip(h1.split(' '))
                .take_while(|(a, b)| a == b)
                .count();
            if prefix >= 2
                && og
                    .match_indices(' ')
                    .nth(prefix - 1)
                    .is_some_and(|(i, _)| og[i + 1..].contains(' ') && h1.ends_with(&og[i..]))
            {
                return h1.into();
            }
        }
        return og.into();
    }
    if h1.contains(" - ")
        && title.strip_prefix(h1).is_some_and(|s| s.starts_with(" - "))
        && !og.is_empty()
        && h1.ends_with(og)
    {
        return h1.into();
    }
    let mut best = title;
    if let Some(sep) = ["|", " - ", "_", "/", " » "]
        .into_iter()
        .find(|s| title.contains(s))
    {
        // A unit or label in the heading itself may contain the separator.
        // If both metadata fields supply the same branded title, the
        // extra heading segment can be an editorial category.
        if (sep == "/" || sep == "|" && !og.split_whitespace().eq(title.split_whitespace()))
            && h1.contains(sep)
            && title.strip_prefix(h1).is_some_and(|rest| {
                rest.starts_with(" | ") || rest.starts_with(" : ") || rest.starts_with(" - ")
            })
        {
            return h1.into();
        }
        best = "";
        // A slash inside a date or a budget year is not a section boundary.
        let mut start = 0;
        for (i, separator) in title.match_indices(sep).chain([(title.len(), "")]) {
            if separator == "/"
                && i > 0
                && title.as_bytes()[i - 1].is_ascii_digit()
                && title.as_bytes().get(i + 1).is_some_and(u8::is_ascii_digit)
            {
                continue;
            }
            let part = title[start..i].trim();
            start = i + separator.len();
            if !h.is_empty() && title_key(part).contains(&h) {
                best = part;
                break;
            }
            if part.chars().count() > best.chars().count() {
                best = part
            }
        }
    }
    if !h.is_empty() && title_key(best) == h {
        h1.into()
    } else {
        best.into()
    }
}

static NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
 r"(?i)(?:^|[-_\s])(comment[s]?|footer|share|social|related|paywall[-_]+(?:paid[-_]?)?offers?|subscribe|articleRegist(?:ration)?|breadcrumb[s]?|menu|byline|newsletter|recommendedlinks|promo|cookie|navigation|story[-_]highlights|postmetadata|series-pagination|episodes[-_]+list|sharetext|resourceToolBar|see-also-links|notification[-_]?popup|loading[-_]indicator|login[-_](?:panel|set|form))(?:$|[-_\s])"
).unwrap()
});
static CAPTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:^|[-_\s])caption(?:$|[-_\s])").unwrap());

// Scraper interns the search key before binary search. Avoid that
// work on the hot path, especially for non-standard data attributes.
fn data_attr<'a>(e: ElementRef<'a>, key: &str) -> Option<&'a str> {
    let attrs = &e.value().attrs;
    if attrs.len() > 12 {
        return e.attr(key);
    }
    attrs.iter().find_map(|(name, value)| {
        (name.ns.is_empty() && name.local.as_ref() == key).then_some(value.as_ref())
    })
}

fn id_or_class(e: ElementRef<'_>) -> impl Iterator<Item = &str> {
    // Both attributes are tested together for every candidate element.
    // Scan the existing names once instead of interning two search keys.
    e.value().attrs.iter().filter_map(|(name, value)| {
        (name.ns.is_empty() && matches!(name.local.as_ref(), "id" | "class"))
            .then_some(value.as_ref())
    })
}

fn has_itemprop(e: ElementRef, name: &str) -> bool {
    e.attr("itemprop")
        .is_some_and(|props| props.split_ascii_whitespace().any(|prop| prop == name))
}

fn article_body(e: ElementRef) -> bool {
    has_itemprop(e, "articleBody")
}

fn named(e: ElementRef, token: &str) -> bool {
    id_or_class(e)
        .flat_map(str::split_ascii_whitespace)
        .any(|value| value.eq_ignore_ascii_case(token))
}

fn deck(e: ElementRef) -> bool {
    named(e, "dek")
        || named(e, "news-intro")
        || named(e, "article-farii-title")
        || has_itemprop(e, "description")
        || data_attr(e, "data-article-lead").is_some()
        || e.value().classes().any(|v| {
            matches!(
                v,
                "article__sapo"
                    | "lead_container"
                    | "section-lead"
                    | "content-detail-first-paragraph"
            )
        })
        || (e.value().name() == "p"
            && e.value().classes().any(|class| {
                class.rsplit(['-', '_']).next() == Some("subtitulo")
                    || matches!(class, "summary" | "lead" | "note")
                        && e.parent()
                            .and_then(ElementRef::wrap)
                            .is_some_and(|parent| match class {
                                "summary" => named(parent, "page-content-inner"),
                                _ => {
                                    parent.value().name() == "main"
                                        && named(parent, "wrap")
                                        && (class == "lead"
                                            || e.prev_siblings()
                                                .find_map(ElementRef::wrap)
                                                .is_some_and(|prev| named(prev, "tw")))
                                }
                            })
            }))
}

fn photo_credit(e: ElementRef) -> bool {
    named(e, "credit")
        && e.parent().and_then(ElementRef::wrap).is_some_and(|parent| {
            parent
                .child_elements()
                .any(|child| child.value().name() == "img")
        })
}

// Some single-post themes reveal the entire page on DOM ready. Require
// the show call as the first statement, never inside a conditional.
fn reveals_post_on_ready(body: ElementRef) -> bool {
    named(body, "single-post")
        && body
            .prev_siblings()
            .filter_map(ElementRef::wrap)
            .any(|head| {
                head.value().name() == "head"
                    && head.child_elements().any(|script| {
                        script.value().name() == "script"
                            && script.attr("src").is_none()
                            && script.attr("type").is_none()
                            && script.text().any(|js| {
                                js.split_once("jQuery(document).ready(function($) {")
                                    .is_some_and(|(_, rest)| {
                                        rest.trim_start().starts_with("$('body').show();")
                                    })
                            })
                    })
            })
}

// Inspect inline declarations only. Stylesheets and script-driven visibility
// are outside the offline parser.
fn inline_hidden_style(style: &str) -> bool {
    let (none, hidden) = inline_visibility(style);
    none || hidden
}

fn inline_display_none(style: &str) -> bool {
    inline_visibility(style).0
}

// Some page builders mask the layout while generating its CSS. Limit this
// exception to complete layouts, never a hidden paragraph or continuation.
fn masked_layout(e: ElementRef) -> bool {
    let Some(parent) = e.parent().and_then(ElementRef::wrap) else {
        return false;
    };
    let layout = match parent.value().name() {
        "body" if e.value().name() == "platform-shell" && e.attr("app-id") == Some("news") => {
            e.child_elements().any(|c| {
                c.attr("data-platform-shell-fallback").is_some()
                    && c.attr("aria-hidden") == Some("true")
            }) && e.child_elements().any(|c| {
                c.attr("data-platform-shell-page").is_some()
                    && c.descendants()
                        .filter_map(ElementRef::wrap)
                        .any(|m| m.value().name() == "main")
            })
        }
        "main" => {
            named(e, "themify_builder_content")
                && named(e, "tb_generate_css")
                && e.child_elements()
                    .filter(|n| named(*n, "module_row"))
                    .nth(1)
                    .is_some()
                && e.descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|n| n.value().name() == "h1")
        }
        "td" => {
            named(parent, "layout-content") && e.attr("id") == Some("content") && {
                let mut sections = e.child_elements().map(|n| n.attr("class"));
                sections.next() == Some(Some("article-top"))
                    && sections.next() == Some(Some("article-content"))
                    && match sections.next() {
                        Some(Some("article-comments")) => sections.next().is_none(),
                        Some(Some("article-projects")) => sections.eq([
                            Some("section-header"),
                            Some("articles"),
                            Some("article-comments"),
                        ]),
                        _ => false,
                    }
            }
        }
        _ => false,
    };
    layout
        && !std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .any(|n| access_marker(n) || id_or_class(n).any(|s| RESTRICTED.is_match(s)))
}

fn inline_visibility(style: &str) -> (bool, bool) {
    use cssparser::{Delimiter, ParseError, Parser, ParserInput};
    let mut input = ParserInput::new(style);
    let mut parser = Parser::new(&mut input);
    let mut display = None;
    let mut visibility = None;
    while !parser.is_exhausted() {
        let result: Result<_, ParseError<'_, ()>> =
            parser.parse_until_after(Delimiter::Semicolon, |p| {
                let is_display = p.try_parse(|p| p.expect_ident_matching("display")).is_ok();
                if !is_display {
                    p.expect_ident_matching("visibility")?;
                }
                p.expect_colon()?;
                let hidden = p
                    .try_parse(|p| {
                        p.expect_ident_matching(if is_display { "none" } else { "hidden" })
                    })
                    .is_ok();
                if !hidden {
                    p.next()?;
                    while p.try_parse(|p| p.expect_ident_cloned()).is_ok() {}
                }
                let important = p.try_parse(cssparser::parse_important).is_ok();
                Ok((is_display, important, hidden))
            });
        if let Ok((is_display, important, hidden)) = result {
            let slot = if is_display {
                &mut display
            } else {
                &mut visibility
            };
            if important || !matches!(slot, Some((true, _))) {
                *slot = Some((important, hidden));
            }
        }
    }
    (
        matches!(display, Some((_, true))),
        matches!(visibility, Some((_, true))),
    )
}

// A channel invitation can use the same markup as a story segment.
// Require matching links framing the block and a follow prompt.
fn channel_invitation(first: ElementRef) -> Option<NodeId> {
    let url = first.child_elements().next().and_then(|a| {
        a.attr("href").filter(|url| {
            !url.is_empty()
                && a.text().next().is_some_and(|t| {
                    t.trim_start()
                        .get(..5)
                        .is_some_and(|v| v.eq_ignore_ascii_case("join "))
                })
                && a.text().eq(first.text())
        })
    })?;
    first
        .next_siblings()
        .filter_map(ElementRef::wrap)
        .take(8)
        // An unclosed formatting tag can wrap the final paragraph after
        // HTML tree repair. Only follow a direct paragraph in that case.
        .map_while(|e| match e.value().name() {
            "p" => Some(e),
            "strong" | "em" | "b" => e.child_elements().find(|child| child.value().name() == "p"),
            _ => None,
        })
        .find(|last| {
            last.descendants().filter_map(ElementRef::wrap).any(|a| {
                a.attr("href") == Some(url)
                    && a.text().any(|s| s.trim().eq_ignore_ascii_case("follow"))
            })
        })
        .map(|e| e.id())
}

fn read_also_label(p: ElementRef) -> bool {
    p.value().name() == "p"
        && p.text()
            .next()
            .is_some_and(|s| matches!(s.trim(), "Διαβάστε επίσης:" | "Read also:" | "Read more:"))
        && p.text().nth(1).is_none()
}

fn linked_headline(p: ElementRef) -> bool {
    p.value().name() == "p"
        && p.child_elements().next().is_some_and(|bold| {
            matches!(bold.value().name(), "strong" | "b")
                && bold.child_elements().next().is_some_and(|a| {
                    a.value().name() == "a" && a.attr("href").is_some() && a.text().eq(p.text())
                })
        })
}

fn related_paragraph(p: ElementRef) -> bool {
    let Some(first) = p.child_elements().next() else {
        return false;
    };
    if first.value().name() == "a" {
        return first.attr("href").is_some()
            && first.text().next().is_some_and(|s| {
                let text = s.trim_start();
                text.starts_with("আরও পড়ুন:") || text.starts_with("আরও পড়ুন:")
            })
            && first.text().eq(p.text());
    }
    if !matches!(first.value().name(), "strong" | "b") {
        return false;
    }
    if read_also_label(p) {
        return next_element(p).is_some_and(linked_headline);
    }
    // Only consecutive bold, fully linked headlines after an explicit label.
    // Bound the backward scan on pages containing long lists of links.
    linked_headline(p)
        && p.prev_siblings()
            .filter_map(ElementRef::wrap)
            .take(12)
            .find(|&prev| !linked_headline(prev))
            .is_some_and(read_also_label)
}

fn promotional_callout(e: ElementRef) -> bool {
    if e.value().name() == "p" && related_paragraph(e) {
        return true;
    }
    // A signup panel can put its label on a heading and its pitch outside the form.
    let signup = match e.value().name() {
        "div" => data_attr(e, "data-btn").is_some_and(|label| {
            let action = label.to_ascii_lowercase();
            action.contains("subscrib") || action.contains("suscrib")
        }),
        "section" => e.attr("aria-labelledby").is_some_and(|label| {
            label
                .split(['-', '_'])
                .any(|word| word.eq_ignore_ascii_case("newsletter"))
        }),
        _ => false,
    };
    if signup
        && e.descendants()
            .filter_map(ElementRef::wrap)
            .any(|child| child.value().name() == "input" && child.attr("type") == Some("email"))
    {
        return true;
    }

    // A registration panel may have no semantic class. Require both a
    // members-only notice and an explicit login-to-continue link.
    if e.value().name() == "div"
        && e.child_elements().next().is_some_and(|p| {
            p.value().name() == "p" && p.text().take(3).any(|s| s.contains("続きは会員限定"))
        })
        && e.descendants().filter_map(ElementRef::wrap).any(|a| {
            a.value().name() == "a" && a.text().any(|s| s.contains("ログインして続きを読む"))
        })
    {
        return true;
    }
    if e.value().name() == "div"
        && named(e, "restrictblock-wrapper")
        && e.descendants()
            .filter_map(ElementRef::wrap)
            .any(|child| named(child, "soft-paywall"))
    {
        return true;
    }
    if let Some(classes) = e.attr("class") {
        if classes.contains("google-news")
            && (named(e, "google-news") || named(e, "google-news-wrapper"))
            && e.descendants().filter_map(ElementRef::wrap).any(|a| {
                a.attr("href").is_some_and(|url| {
                    url.starts_with("https://www.google.com/preferences/source?")
                        || url.starts_with("https://news.google.com/publications/")
                })
            })
        {
            return true;
        }
        if (classes.contains("below-content") && named(e, "below-content") && named(e, "widget"))
            || (classes.contains("entry-bottom")
                && named(e, "entry-bottom")
                && e.child_elements().any(|c| named(c, "widget"))
                && e.text().any(|t| t.contains('©')))
        {
            return true;
        }
        if classes.contains("donation-banner") || classes.contains("vdp-google-fonti") {
            return named(e, "donation-banner") || named(e, "vdp-google-fonti");
        }
        if classes.contains("texto-extra")
            && named(e, "texto-extra")
            && e.descendants().filter_map(ElementRef::wrap).any(|a| {
                a.attr("href")
                    .is_some_and(|u| u.starts_with("https://chat.whatsapp.com/"))
            })
        {
            return true;
        }
        if classes.contains("has-text-align-center")
            && e.value().name() == "p"
            && e.child_elements().any(|b| {
                b.value().name() == "strong"
                    && b.child_elements().any(|a| {
                        a.attr("href")
                            .is_some_and(|u| u.starts_with("https://www.youtube.com/"))
                            && a.text().eq(e.text())
                    })
            })
        {
            return true;
        }
    }
    if e.value().name() == "p"
        && e.parent().and_then(ElementRef::wrap).is_some_and(|p| {
            p.attr("class")
                .is_some_and(|s| s.contains("news-reader__content"))
        })
        && next_element(e).is_none()
    {
        let message = e.text().take(8).collect::<String>();
        if message.trim_start().starts_with("Para acompanhar") && message.contains("baixe") {
            return true;
        }
    }
    if e.attr("id") == Some("pitch") {
        return e
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|node| node.attr("href").is_some_and(|url| url.contains("/ecap/")));
    }
    named(e, "content-highlight")
        && e.descendants()
            .filter_map(ElementRef::wrap)
            .filter(|node| node.value().name() == "a")
            .filter_map(|node| node.attr("href"))
            .any(|url| {
                url.split('/').any(|part| {
                    matches!(part, "submissions" | "giveaway" | "sweepstakes")
                        || part.starts_with("win-")
                })
            })
}

// Some comment widgets put their participation rules in an unmarked sibling.
fn comment_policy(e: ElementRef) -> bool {
    if e.value().name() != "div"
        || !next_element(e).is_some_and(|next| named(next, "fb-comments"))
        || !e.child_elements().all(|node| node.value().name() == "p")
    {
        return false;
    }
    let mut privacy = false;
    let mut terms = false;
    for href in e
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter_map(|node| node.attr("href"))
    {
        privacy |= href.ends_with("/privacy.html");
        terms |= href.ends_with("/terms.html");
    }
    privacy && terms
}

// A layout can describe the placement or absence of a widget. Strip only
// the modifier so that e.g. "promo-with-share" still matches "promo".
static LAYOUT_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)(?:^|[-_])(?:
            (?:no|with|has|have|disable)[-_](?:
                share(?:[-_](?:float|sticky)(?:[-_]in)?)?
            )
            |no-breadcrumbs|layout-footer-gap|main-and-footer-wrapper
            |social[-_]after[-_]title
        )$",
    )
    .unwrap()
});

// Only retry page layout labels that can enclose a story. Never relax a
// separate widget token on the same element.
static STORY_LAYOUT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?:^|[-_])(?:hide-on-mobile-menu|with-sticky-social|page-sticky-ads|mega_main_menu-[0-9]+(?:-[0-9]+)*|transition-content-and-menu|off-canvas-menu-wrap|sin-menu-principal|has-side-ads|article-layout--ads|main-social-container(?:--alt|--grayscale)?|ad-wallpaper-surface)$"
).unwrap()
});
static WIDGET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)(?:^|[-_\s])(?:sidebar|widget|teaser|recommended|carousel|related|footer)(?:$|[-_\s])"
).unwrap()
});
// Some article layouts wrap the editor and its adjacent ad columns
// together. Only consider the inner body on an otherwise empty page.
fn layout_body(e: ElementRef) -> bool {
    if e.attr("property") == Some("articleBody") {
        return e
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|a| named(a, "comment-section") && site_setting(a, "comment-section"));
    }
    e.value().name() == "div"
        && named(e, "main-content")
        && e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|parent| parent.value().classes().any(|name| ad_layout(parent, name)))
}

fn ad_layout(e: ElementRef, name: &str) -> bool {
    if e.value().name() != "div" {
        return false;
    }
    if let Some(prefix) = name.strip_suffix("-ads-sidebar-sticky-container") {
        if WIDGET.is_match(prefix) {
            return false;
        }
        return !NOISE.is_match(prefix)
            && e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| p.value().name() == "article");
    }
    if let Some(prefix) = name.strip_suffix("-sm-ad") {
        return !NOISE.is_match(prefix) && e.child_elements().any(|n| n.value().name() == "h1");
    }
    name.contains("_ad_")
        && !WIDGET.is_match(name)
        && !NOISE.is_match(&name.replace("_ad_", "_"))
        && e.child_elements().any(article_body)
}

static BRANDING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[-_])ads-branding(?:--be-native|__content(?:-inner)?)?$").unwrap()
});
// Responsive width calculations may reserve space for an ad elsewhere.
// Only make an exception for an explicitly free article with a heading.
fn free_article(e: ElementRef) -> bool {
    free_article_matching(e, None)
}

fn free_article_matching(e: ElementRef, heading: Option<&str>) -> bool {
    article_access(e, heading) == Some(true)
}

// None means the publisher supplied no access declaration. Contradictory
// declarations are treated as restricted for layout recovery.
fn article_access(e: ElementRef, heading: Option<&str>) -> Option<bool> {
    let declared_free = |item: &serde_json::Value| {
        item["isAccessibleForFree"] == true
            || item["isAccessibleForFree"] == "true"
            || (named(e, "floating-ad-container") && item["isAccessibleForFree"] == "True")
    };
    article_declaration(e, |item| {
        declared_free(item)
            && heading.is_none_or(|h| item["headline"].as_str() == Some(h))
            && item
                .get("hasPart")
                .is_none_or(|v| v.as_array().is_some_and(|a| a.iter().all(declared_free)))
    })
}

// A faded paragraph can be the only public teaser. Require the publisher
// to identify the restricted part as the following paywall, excluding
// the teaser itself and any of its ancestors.
fn outside_paywall(e: ElementRef) -> bool {
    e.parent()
        .and_then(ElementRef::wrap)
        .is_some_and(|p| p.value().name() == "article")
        && e.child_elements().any(|c| c.value().name() == "p")
        && !e
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|c| named(c, "paywall"))
        && !std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .any(|a| a.value().classes().any(|v| v == "paywall"))
        && article_declaration(e, |item| {
            let Some([part]) = item["hasPart"].as_array().map(Vec::as_slice) else {
                return false;
            };
            item["isAccessibleForFree"] == false
                && part["@type"] == "WebPageElement"
                && part["isAccessibleForFree"] == false
                && part["cssSelector"] == ".paywall"
        }) == Some(true)
}

fn article_declaration(
    e: ElementRef,
    mut accepts: impl FnMut(&serde_json::Value) -> bool,
) -> Option<bool> {
    let root = e.ancestors().filter_map(ElementRef::wrap).last()?;
    let mut matched = false;
    for script in root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|v| v.value().name() == "script" && v.attr("type") == Some("application/ld+json"))
    {
        let Some(text) = script
            .text()
            .next()
            .filter(|s| s.contains("isAccessibleForFree"))
        else {
            continue;
        };
        if text.len() > 256 * 1024 || !embedded::active_script(script) || hidden_control(script) {
            return Some(false);
        }
        let Ok(data) = serde_json::from_str::<serde_json::Value>(text) else {
            return Some(false);
        };
        let items = data
            .as_array()
            .or_else(|| data["@graph"].as_array())
            .map(Vec::as_slice)
            .unwrap_or_else(|| std::slice::from_ref(&data));
        let mut declared = false;
        for item in items
            .iter()
            .filter(|item| item.get("isAccessibleForFree").is_some())
        {
            declared = true;
            // The hero video can have its own public access declaration.
            // It says nothing about access to the accompanying article.
            if item["@type"] == "VideoObject" && !embedded::restricted_part(item) {
                continue;
            }
            if matched
                || !matches!(item["@type"].as_str(), Some("Article" | "NewsArticle"))
                || !accepts(item)
            {
                return Some(false);
            }
            matched = true;
        }
        if !declared {
            return Some(false);
        }
    }
    matched.then_some(true)
}

fn open_graph<'a>(root: ElementRef<'a>, property: &str) -> Option<&'a str> {
    root.descendants()
        .filter_map(ElementRef::wrap)
        .find(|v| v.value().name() == "meta" && v.attr("property") == Some(property))?
        .attr("content")
}

fn sponsored_article(e: ElementRef) -> bool {
    let Some(root) = e.ancestors().filter_map(ElementRef::wrap).last() else {
        return false;
    };
    open_graph(root, "og:type") == Some("SponsoredArticle")
        && article_access(e, None).is_none()
        && open_graph(root, "og:title").is_some_and(|title| {
            !title.is_empty()
                && e.descendants().filter_map(ElementRef::wrap).any(|h| {
                    h.value().name() == "h1"
                        && h.text().collect::<String>().trim() == title
                        && h.ancestors()
                            .filter_map(ElementRef::wrap)
                            .any(|a| a.value().name() == "article")
                })
        })
}

// A page column can be an aside even when it contains the primary post.
// Require independent heading and lead matches, and stop before comments.
fn sidebar_post(doc: &Html) -> Option<String> {
    let root = doc.root_element();
    if open_graph(root, "og:type")? != "article" {
        return None;
    }
    let title = open_graph(root, "og:title")?.trim();
    let lead = open_graph(root, "og:description")?
        .chars()
        .take(60)
        .collect::<String>();
    if title.is_empty() || lead.chars().count() < 60 {
        return None;
    }
    let empty = HashSet::new();
    let visible = |e| !hidden(e, false, &empty, false, false);
    let body = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "div" && named(*e, "post-body"))?;
    let section = body.parent().and_then(ElementRef::wrap)?;
    if section.value().name() != "section"
        || !section
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|a| a.value().name() == "aside")
        || !std::iter::once(body)
            .chain(body.ancestors().filter_map(ElementRef::wrap))
            .all(visible)
        || !section.child_elements().any(|h| {
            h.value().name() == "h2" && visible(h) && h.text().collect::<String>().trim() == title
        })
    {
        return None;
    }
    let paragraphs = body
        .child_elements()
        .skip_while(|p| p.value().name() != "p")
        .take_while(|p| p.value().name() == "p")
        .map(|p| p.html())
        .collect::<String>();
    let story = parse_document(
        &Html::parse_document(&format!("<article>{paragraphs}</article>")),
        "",
        "",
        &empty,
        false,
    )
    .text;
    (story.contains(&lead) && story.contains("\n\n")).then_some(story)
}

fn site_setting(e: ElementRef, token: &str) -> bool {
    let page_root = || {
        e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.value().name() == "body")
    };
    match token {
        "-menu-off-canvas" | "-menu-icon-small" | "-menu-dropdown" => {
            named(e, "site") && page_root()
        }
        "float-menu" | "float-sidebar" => named(e, "body-wrapper") && page_root(),
        "vcv-content--header-footer" => named(e, "vcv-content") && e.value().name() == "section",
        "menu" => {
            e.value().name() == "section" && named(e, "news") && named(e, "article") && page_root()
        }
        "comment-section" => {
            e.value().name() == "section"
                && e.value()
                    .classes()
                    .any(|name| name.starts_with("news-detail-"))
                && e.descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|n| n.value().name() == "h1")
        }
        "social-after-content" => {
            named(e, "entry-content-wrap")
                && e.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|p| p.value().name() == "article")
        }
        _ => false,
    }
}
// Options on the page frame name a widget's placement, not a widget.
fn widget_setting(e: ElementRef, token: &str) -> bool {
    match token {
        "widget-title-fill-and-border" => e.value().name() == "body",
        "with-sidebar-wrapper"
        | "with-sidebar-content"
        | "with-sidebar-container"
        | "with-sidebar-left"
        | "with-sidebar-right" => e.value().name() == "div",
        _ => site_setting(e, token),
    }
}

// A WordPress post and its page wrapper can be tagged as commentary.
// Keep suppressing the actual comment list and any separate widget class.
fn commentary_taxonomy(e: ElementRef, token: &str) -> bool {
    static TERM: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:category|tag|[a-z]+_categories)-(?:[a-z]+-)*comment(?:_[a-z]+)?$").unwrap()
    });
    TERM.is_match(token)
        && !NOISE.is_match(&token.replace("comment", "topic"))
        && e.value().classes().any(|c| c == token)
        && ((named(e, "status-publish") && named(e, "hentry"))
            || (e.value().name() == "section"
                && named(e, "content-area")
                && e.child_elements()
                    .any(|child| child.value().name() == "main" && named(child, "site-main"))))
}

// A utility class can set a grid column or refer to a widget's height.
fn layout_variable(token: &str) -> bool {
    static UTILITY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:[a-z0-9]+:)*(?:\[--[a-zA-Z0-9_-]+:[^\]]+\]|[pm][tblrxy]?-\[(?:calc\()?var\(--[^\]]+\])$").unwrap()
    });
    (token.ends_with(']') && UTILITY.is_match(token))
        || (token.ends_with(')') && token.contains(":pb-(--"))
}

// A full-height page shell can subtract a fixed footer or ad banner from
// the viewport. Only that CSS utility is neutral, not other class tokens.
fn viewport_height(e: ElementRef, token: &str) -> bool {
    static HEIGHT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:[a-z0-9]+:)*min-h-\[calc\(100[dls]?vh-var\(--[a-zA-Z0-9_-]+(?:,0(?:px)?)?\)\)\]$",
        )
        .unwrap()
    });
    token.ends_with("))]")
        && HEIGHT.is_match(token)
        && e.value().name() == "div"
        && e.value().classes().any(|c| c == token)
        && e.child_elements().any(|n| n.value().name() == "main")
        && !unrelated_detail(e)
        && !restricted_region(e)
}

// A dateline outside the layout can prevent the empty-body retry. On the
// first pass require a distinct story region and sustained prose inside it.
fn story_column(e: ElementRef, token: &str) -> bool {
    let region = match token {
        "social-after-content" if site_setting(e, token) => "entry-content",
        "d-main-social-container"
        | "d-main-social-container--alt"
        | "d-main-social-container--grayscale"
            if named(e, "d-the-article__main") =>
        {
            "js-content-single-text"
        }
        "has-fixed-share" => "asset-content",
        "thb-post-share-container" => "entry-content",
        "@article:min-h-share-rail" => "article-flow",
        "social-embeds-responsive" => "post__content",
        "post-with-sticky-share" => "body-description",
        _ => return false,
    };
    let Some(body) = e.descendent_elements().find(|v| named(*v, region)) else {
        return false;
    };
    let article = std::iter::once(body)
        .chain(body.ancestors().filter_map(ElementRef::wrap))
        .find(|a| a.value().name() == "article");
    article.is_some_and(|a| !named(a, "related") && !named(a, "paywall") && !named(a, "premium"))
        && body
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|p| p.value().name() == "p" && p.text().flat_map(str::chars).nth(79).is_some())
            .nth(1)
            .is_some()
        && article_access(e, None) != Some(false)
}

fn embedded_post(e: ElementRef) -> bool {
    named(e, "wp-block-post-content") && named(e, "entry-content")
}

// A parsed content widget lists styles for every embedded block.
// Keep filtering the actual newsletter, byline and caption descendants.
fn widget_catalog(e: ElementRef) -> bool {
    named(e, "widget-content-parsed")
        && named(e, "flw-article-text-content")
        && e.descendants()
            .filter_map(ElementRef::wrap)
            .any(|v| v.attr("id") == Some("article-body"))
}

// Hidden slide captions are often a long list of unrelated headlines.
// A responsive override such as d-md-block can make the same text visible.
fn hidden_slide_heading(e: ElementRef, value: &str) -> bool {
    if !value.contains("title")
        || e.value().name() != "p"
        || !value
            .split_ascii_whitespace()
            .any(|c| c.rsplit(['-', '_']).next() == Some("title"))
    {
        return false;
    }
    let Some(panel) = e.parent().and_then(ElementRef::wrap) else {
        return false;
    };
    named(panel, "d-none")
        && !panel
            .value()
            .classes()
            .any(|c| c.starts_with("d-") && c != "d-none")
        && panel
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|slide| {
                named(slide, "swiper-slide")
                    && slide.child_elements().any(|c| c.value().name() == "figure")
            })
}

// A compact, timestamped strip of links can outrank the page's actual story.
// Do not suppress stock symbols, prose or article containers on name alone.
fn headline_ticker(e: ElementRef, value: &str) -> bool {
    if !value.contains("ticker")
        || !matches!(e.value().name(), "div" | "section" | "aside" | "ul")
        || !value
            .split_ascii_whitespace()
            .any(|t| t == "ticker" || t.ends_with("-ticker") || t.ends_with("_ticker"))
    {
        return false;
    }
    let mut links = 0;
    let mut timestamp = false;
    for (i, node) in e.descendants().enumerate() {
        if i >= 64 {
            return false;
        }
        let Some(child) = ElementRef::wrap(node) else {
            continue;
        };
        match child.value().name() {
            "time" => timestamp = true,
            "a" if child.attr("href").is_some() => links += 1,
            "a" | "div" | "span" | "svg" | "use" | "li" | "strong" | "small" | "i" => (),
            _ => return false,
        }
    }
    timestamp && links >= 2
}

// A layout can name the space reserved for a menu. Require the
// adjacent reading column or a top-level wrapper around the page's main.
// The children and any other noise tokens still go through normal filters.
fn editorial_columns(e: ElementRef, token: &str) -> bool {
    if e.value().name() != "div" {
        return false;
    }
    if !matches!(token, "row-column-menu-left" | "close-menu-container")
        || id_or_class(e).any(|v| RESTRICTED.is_match(v))
        || article_access(e, None) == Some(false)
    {
        return false;
    }
    match token {
        "row-column-menu-left" if named(e, "row") => {
            e.child_elements().any(|c| c.value().name() == "aside")
                && e.child_elements().any(|c| {
                    c.value().name() == "section" && named(c, "it-page-sections-container")
                })
        }
        // The page itself can dismiss a menu. Keep the menu filtered unless
        // the wrapper is at the page root and encloses a public article.
        "close-menu-container" => {
            e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| p.value().name() == "body")
                && e.child_elements().any(|m| {
                    m.value().name() == "main"
                        && m.descendent_elements().any(|h| h.value().name() == "h1")
                        && m.descendent_elements()
                            .any(|a| a.value().name() == "article")
                })
                && !e.descendants().filter_map(ElementRef::wrap).any(|n| {
                    let attrs = visibility_attrs(n);
                    attrs.inert
                        || restricted_region(n)
                        || attrs.access_flag && noneditorial_attributes(n)
                })
        }
        _ => false,
    }
}

// Some off-canvas menus move the entire page next to a separate panel.
// Exempt only the paired layout and page, never the panel or the menu.
fn menu_story_layout(e: ElementRef, token: &str) -> bool {
    let Some((prefix, kind)) = token.rsplit_once('-') else {
        return false;
    };
    if !prefix.ends_with("-menu") || e.value().name() != "div" {
        return false;
    }
    let (layout, page) = match kind {
        "layout" => {
            let Some(page) = e
                .child_elements()
                .find(|node| named(*node, &format!("{prefix}-page")))
            else {
                return false;
            };
            (e, page)
        }
        "page" => {
            let Some(layout) = e.parent().and_then(ElementRef::wrap) else {
                return false;
            };
            if !named(layout, &format!("{prefix}-layout")) {
                return false;
            }
            (layout, e)
        }
        _ => return false,
    };
    let panel = format!("{prefix}-panel");
    layout
        .child_elements()
        .any(|node| node.value().name() == "aside" && named(node, &panel))
        && page.child_elements().any(|node| {
            node.value().name() == "main"
                && node
                    .descendent_elements()
                    .any(|n| n.value().name() == "article")
        })
}

// A feature template can mark every column as shareable. Require the
// headline in a sibling column and sustained unlinked prose in this one.
fn shared_story_column(e: ElementRef) -> bool {
    let Some(parent) = e.parent().and_then(ElementRef::wrap) else {
        return false;
    };
    parent
        .value()
        .classes()
        .any(|v| v.ends_with("-FeatureArticle"))
        && e.descendent_elements()
            .take(512)
            .filter(|node| {
                node.value().name() == "p"
                    && node
                        .children()
                        .filter_map(|child| child.value().as_text())
                        .any(|text| text.trim().chars().nth(49).is_some())
            })
            .nth(2)
            .is_some()
        && parent.child_elements().any(|node| {
            node != e
                && named(node, "share")
                && node.child_elements().any(|h| h.value().name() == "h1")
        })
}

// Retain the access and story-identity checks for the layouts that
// used to need an exception to the placement filter. A placement name
// on its own is neither a denial nor permission to ignore one.
fn publication_conflict(e: ElementRef, denied: &mut Option<bool>) -> bool {
    id_or_class(e)
        .filter(|s| s.contains("ad"))
        .flat_map(str::split_ascii_whitespace)
        .any(|token| match token {
            token
                if token.starts_with("min-[")
                    && token.contains("]:w-[calc(")
                    && token.contains("var(--")
                    && token.split(['-', '_']).any(|s| matches!(s, "ad" | "ads"))
                    && token.ends_with("))]") =>
            {
                match e
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .last()
                    .and_then(|root| open_graph(root, "og:type"))
                {
                    Some("advertisement") => true,
                    Some("SponsoredArticle") => !sponsored_article(e),
                    _ => *denied.get_or_insert_with(|| article_access(e, None) == Some(false)),
                }
            }
            // Only this format also accepts the legacy spelling "True".
            "floating-ad-container" => article_access(e, None) == Some(false),
            "ad_portal"
            | "ad-cover-content"
            | "ads_parent"
            | "cuerpo-ad"
            | "ads-block-content"
            | "sticky-ads-inbody"
            | "disable-auto-google-ads"
            | "col-ad-300"
            | "ecom-ad-content"
            | "c-page-sticky-ads"
            | "ads"
            | "ad" => *denied.get_or_insert_with(|| article_access(e, None) == Some(false)),
            _ => false,
        })
}

// The caller passes a value from id_or_class(e), so each token already
// belongs to this element. Only class-specific rules need to check its source.
fn noise(
    e: ElementRef,
    value: &str,
    retry: bool,
    branding: bool,
    layout: Option<&layout_recovery::Page<'_>>,
) -> bool {
    if value.contains("author__bio-wrapper")
        && named(e, "author__bio-wrapper")
        && e.child_elements().any(|c| named(c, "author__biography"))
    {
        return true;
    }
    // A publisher may append whole additional posts outside the main story.
    if value.contains("more-posts-wrapper")
        && named(e, "more-posts-wrapper")
        && e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.value().name() == "body")
        && e.prev_siblings().filter_map(ElementRef::wrap).any(|prev| {
            prev.descendent_elements().any(|m| {
                m.value().name() == "main"
                    && m.descendants()
                        .filter_map(ElementRef::wrap)
                        .any(|v| v.value().name() == "article")
            })
        })
    {
        return true;
    }
    if headline_ticker(e, value) || hidden_slide_heading(e, value) {
        return true;
    }
    if let Some(prefix) = value.strip_suffix("-ad-top-bot") {
        if e.attr("id") == Some(value)
            && named(e, "document_content")
            && e.descendent_elements()
                .any(|d| named(d, "document_summary_content"))
        {
            return NOISE.is_match(prefix) || !owner_layout::corroborated_summary(e);
        }
    }
    // Some layout columns house ads alongside an explicit editorial body.
    if value.ends_with("-ads-container")
        && e.attr("id") == Some(value)
        && !NOISE.is_match(value.trim_end_matches("-ads-container"))
        && e.child_elements()
            .any(|child| child.attr("id") == Some("contentarticle"))
    {
        return false;
    }
    if value.contains("disclaimer") && disclaimer::competing_panel(e) {
        return true;
    }
    if value.contains("disclaimer")
        && named(e, "disclaimer")
        && (named(e, "parbase")
            || e.child_elements().any(|heading| {
                heading.child_elements().any(|label| {
                    label.value().name() == "span"
                        && label
                            .text()
                            .any(|text| text.trim().eq_ignore_ascii_case("disclaimer"))
                })
            }))
    {
        return true;
    }
    // Columns before and after an inline promotion can reference its
    // marker in their IDs. The promotional section itself stays excluded.
    if e.value().name() == "section"
        && value.ends_with("-promo")
        && value.contains("-content-")
        && !NOISE.is_match(value.trim_end_matches("-promo"))
        && e.attr("id") == Some(value)
        && e.child_elements()
            .any(|p| p.value().name() == "p" && p.text().flat_map(str::chars).nth(79).is_some())
        && [
            e.prev_siblings().find_map(ElementRef::wrap),
            next_element(e),
        ]
        .into_iter()
        .flatten()
        .any(|v| v.attr("id") == Some("promo"))
    {
        return false;
    }
    if value == "echo_seo_text" && e.value().name() == "section" {
        return true;
    }
    let story_layout = std::cell::LazyCell::new(|| {
        layout.is_some_and(|page| page.owns_story(e) || split_report::marked_wrapper(e, page))
    });
    NOISE.is_match(value)
        && value.split_ascii_whitespace().any(|token| {
            if (token.len() != value.len() && !NOISE.is_match(token))
                || layout_variable(token)
                || viewport_height(e, token)
                || commentary_taxonomy(e, token)
            {
                return false;
            }
            if editorial_columns(e, token)
                || competing_panels::image_tools(e, token)
                || inline_ad_layout::sharing_columns(e, token)
                || (layout_recovery::layout_label(e, token) && *story_layout)
                || (token == "byline" && layout.is_some_and(|page| page.reported_credit(e)))
            {
                return false;
            }
            if matches!(token, "flw-article-author-byline" | "flw-widget-newsletter")
                && widget_catalog(e)
            {
                return false;
            }
            // Published post wrappers also carry arbitrary topic slugs. Only
            // discount actual taxonomy classes, never a separate widget token.
            if (token.starts_with("tag-") || token.starts_with("category-"))
                && named(e, "type-post")
                && named(e, "status-publish")
                && named(e, "hentry")
            {
                return false;
            }
            // Related stories share a layout wrapper with the article. Leave
            // child recommendations subject to their own noise checks.
            if token == "em-single-page-comment" && named(e, "single-blog-details") {
                return false;
            }
            if token == "wp-block-comments"
                && e.value().name() == "div"
                && e.descendants()
                    .filter_map(ElementRef::wrap)
                    .any(embedded_post)
            {
                return false;
            }
            if token == "trt-article-body-wrapper-with-related"
                && e.child_elements()
                    .any(|child| child.attr("id") == Some("TRT-ARTICLE-BODY-ID"))
            {
                return false;
            }
            if branding
                && e.value().name() == "div"
                && BRANDING
                    .find(token)
                    .is_some_and(|m| !NOISE.is_match(&token[..m.start()]))
            {
                return false;
            }
            if token == "footer-fixed"
                && e.value().name() == "div"
                && e.child_elements()
                    .any(|child| child.value().name() == "main")
            {
                return false;
            }
            if (token == "share" && shared_story_column(e))
                || ((token.contains("menu")
                    || token == "navigation"
                    || token.starts_with("footer-"))
                    && owner_layout::story_layout(e, token))
                || ((token.ends_with("-menu-page") || token.ends_with("-menu-layout"))
                    && token
                        .split_once("-menu-")
                        .is_some_and(|(prefix, _)| !NOISE.is_match(prefix))
                    && menu_story_layout(e, token))
            {
                return false;
            }
            // A menu state can be set on the page shell. Only ignore the
            // modifier itself, leaving the navigation and other flags filtered.
            if token
                .strip_suffix("_menu_visible")
                .or_else(|| token.strip_suffix("-menu-visible"))
                .is_some_and(|prefix| !prefix.is_empty() && !NOISE.is_match(prefix))
                && e.value().name() == "div"
            {
                let mut mains = e
                    .child_elements()
                    .filter(|child| child.value().name() == "main");
                if mains.next().is_some_and(|main| {
                    main.descendent_elements()
                        .any(|node| node.value().name() == "h1")
                }) && mains.next().is_none()
                {
                    return false;
                }
            }
            if retry && (ad_layout(e, token) || site_setting(e, token)) {
                return false;
            }
            // WordPress post wrappers carry taxonomy slugs as CSS classes.
            // A topic such as "social" does not identify a sharing widget.
            if (token.starts_with("tag-") || token.starts_with("category-"))
                && token
                    .split(['-', '_'])
                    .any(|part| matches!(part, "social" | "share"))
                && e.value().classes().any(|c| c == token)
                && (named(e, "type-post") || named(e, "content-area"))
            {
                return NOISE.is_match(
                    &token
                        .replace("social", "topic")
                        .replace("fair-share", "fair-topic"),
                );
            }
            // Some themes wrap the entire declared body in a sharing plugin.
            if let Some(prefix) = token.strip_suffix("_social_sharing") {
                if !prefix.is_empty()
                    && !NOISE.is_match(prefix)
                    && e.attr("id") == Some(token)
                    && e.ancestors()
                        .filter_map(ElementRef::wrap)
                        .take(3)
                        .any(|v| has_itemprop(v, "articleBody"))
                    && e.child_elements().any(|v| {
                        v.attr("id") == Some(format!("{prefix}_contents").as_str())
                            && v.child_elements()
                                .filter(|p| matches!(p.value().name(), "p" | "ul" | "ol"))
                                .nth(1)
                                .is_some()
                    })
                {
                    return false;
                }
            }
            // The section wraps both the story and sharing controls. Only
            // exempt the layout token. Descendant widgets still filter normally.
            if let Some(prefix) = token.strip_suffix("__text-share") {
                if e.value().name() == "section"
                    && !prefix.is_empty()
                    && !NOISE.is_match(prefix)
                    && e.child_elements().any(|child| {
                        named(child, &format!("{prefix}__main-content"))
                            && child.child_elements().any(|p| p.value().name() == "p")
                    })
                {
                    return false;
                }
            }
            // A continuous article wrapper incorporates its own permalink.
            // "share" in a stock price slug is not a separate sharing control.
            if token.starts_with("article_scroll_post_")
                && token.contains("-share-")
                && !NOISE.is_match(&token.replace("-share-", "-stock-"))
                && e.value().name() == "div"
                && e.ancestors()
                    .take(6)
                    .filter_map(ElementRef::wrap)
                    .any(|a| a.value().name() == "main")
            {
                let outer = token.starts_with("article_scroll_post_http")
                    && named(e, "container")
                    && e.descendants()
                        .take(512)
                        .filter_map(ElementRef::wrap)
                        .any(|a| a.value().name() == "article");
                // Inner wrappers flatten the relative path into a class.
                // Require exact agreement before ignoring this one token.
                let inner = e.attr("data-page-url").is_some_and(|path| {
                    path.starts_with('/')
                        && !path.starts_with("//")
                        && token["article_scroll_post_".len()..]
                            .bytes()
                            .eq(path.bytes().filter(|&b| b != b'/'))
                }) && e
                    .ancestors()
                    .take(6)
                    .filter_map(ElementRef::wrap)
                    .any(|a| a.value().name() == "article");
                if outer || inner {
                    return false;
                }
            }
            // Post themes put sharing options on the post itself. Require
            // both the post marker and a direct entry wrapper.
            if e.value().name() == "div"
                && matches!(token, "share" | "share-simple" | "bp-horizontal-share")
                && (named(e, "type-post") || named(e, "entry"))
                && e.child_elements().any(|child| {
                    child.value().classes().any(|c| {
                        matches!(c, "entry-inner" | "entry-content" | "post-wrapper-content")
                    })
                })
            {
                return false;
            }
            if retry
                && matches!(e.value().name(), "div" | "section")
                && STORY_LAYOUT
                    .find(token)
                    .is_some_and(|m| !NOISE.is_match(&token[..m.start()]))
            {
                return false;
            }
            // A section can repeat the body’s menu visibility setting.
            // Keep rejecting standalone menus and any other noise tokens.
            if token == "hidden_main_menu"
                && e.value().name() == "section"
                && e.value().classes().any(|c| c == token)
                && e.parent().and_then(ElementRef::wrap).is_some_and(|body| {
                    body.value().name() == "body" && body.value().classes().any(|c| c == token)
                })
            {
                return false;
            }
            // Utility classes may reference widget dimensions in a CSS variable.
            if token.starts_with('[') && token.ends_with(']') && token.contains("var(--") {
                return false;
            }
            // Page layout names sometimes contain widget labels.
            let contains_tag = |tag: &str| {
                e.descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|v| v.value().name() == tag)
            };
            if (e.value().name() == "div"
                || (e.value().name() == "section" && token.starts_with("d-main-social-container")))
                && story_column(e, token)
            {
                return false;
            }
            if e.value().name() == "div" {
                match token {
                    "social-embed"
                        if e.parent()
                            .and_then(ElementRef::wrap)
                            .is_some_and(|p| named(p, "article-body"))
                            && e.child_elements().any(is_status) =>
                    {
                        return false;
                    }
                    // A numbered taxonomy term can accompany the WordPress category.
                    _ if token.strip_prefix("social-net-").is_some_and(|id| {
                        !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
                    }) && named(e, "type-post")
                        && named(e, "category-social-networks") =>
                    {
                        return false;
                    }
                    "td-transition-content-and-menu" if named(e, "td-content-wrap") => {
                        return !contains_tag("article") || !contains_tag("h1");
                    }
                    _ if e.attr("id") == Some("layout")
                        && token
                            .strip_prefix("menu-item-")
                            .is_some_and(|v| v.parse::<u32>().is_ok()) =>
                    {
                        return !contains_tag("h1")
                            || !e
                                .descendants()
                                .filter_map(ElementRef::wrap)
                                .any(|v| named(v, "article-detail"));
                    }
                    // A newsletter published as an article can open with a
                    // chapter of prose inside a table-based email layout.
                    "newsletter-content"
                        if e.parent()
                            .and_then(ElementRef::wrap)
                            .is_some_and(|p| p.value().name() == "td") =>
                    {
                        return !e
                            .child_elements()
                            .any(|c| c.value().name() == "p" && named(c, "chapter-paragraph"))
                    }
                    "group/header-newsletter" => return !contains_tag("article"),
                    "rh_wrap_stick_footer" if named(e, "rh_wrap") => {
                        return !contains_tag("article")
                    }
                    "blog-style-single-share" if named(e, "blog-single") => {
                        return !contains_tag("article") || !contains_tag("h1")
                    }
                    "post-social-in" | "post-social-out" | "social-bottom" => {
                        return !contains_tag("article")
                            || !contains_tag("h1")
                            || !e
                                .descendants()
                                .filter_map(ElementRef::wrap)
                                .any(|v| named(v, "post-content-wrapper"))
                    }
                    "js-non-menu" | "c-non-menu" | "navigation-restored" => {
                        return !contains_tag("main") || !contains_tag("article")
                    }
                    "block-text-sidebar__grid--has-social-share"
                        if named(e, "block-text-sidebar__grid") =>
                    {
                        return !e
                            .child_elements()
                            .any(|v| named(v, "block-text-sidebar__content-column"))
                    }
                    _ => {}
                }
                if token.starts_with("min-[")
                    && token.contains("]:w-[calc(")
                    && token.contains("var(--")
                    && token.ends_with("))]")
                {
                    return !contains_tag("h1") || !(free_article(e) || sponsored_article(e));
                }
                if token == "page-header-A-footer" {
                    return !contains_tag("h1") || !contains_tag("article") || !free_article(e);
                }
                if token == "share-simple" && named(e, "no-share") && named(e, "type-post") {
                    return !contains_tag("h1");
                }
            }
            // Some page builders mark rows that also contain navigation.
            if e.value().name() == "div" {
                // A page grid modifier may indicate the presence of a menu.
                // Require its base class and a structured article under main.
                if let Some(base) = token.strip_suffix("_page_menu") {
                    if !NOISE.is_match(base)
                        && named(e, base)
                        && e.ancestors()
                            .filter_map(ElementRef::wrap)
                            .any(|p| p.value().name() == "main")
                        && e.descendants().filter_map(ElementRef::wrap).any(|a| {
                            a.attr("itemscope").is_some()
                                && matches!(
                                    a.attr("itemtype"),
                                    Some(
                                        "https://schema.org/NewsArticle"
                                            | "http://schema.org/NewsArticle"
                                    )
                                )
                                && a.descendants()
                                    .filter_map(ElementRef::wrap)
                                    .any(article_body)
                                && a.descendants()
                                    .filter_map(ElementRef::wrap)
                                    .any(|v| has_itemprop(v, "headline"))
                        })
                    {
                        return false;
                    }
                }
                if matches!(token, "has-breadcrumb" | "has-breadcrumbs") {
                    return !contains_tag("article") || !contains_tag("h1");
                }
                if token == "responsive-menu-page-wrapper" {
                    return !contains_tag("h1") || !contains_tag("main");
                }
                // A breadcrumb nav and the article can share a page wrapper.
                // Keep filtering the actual nav, and require a separate editor.
                if token == "navigation" {
                    return !contains_tag("h1")
                        || !e.child_elements().any(|c| c.value().name() == "nav")
                        || !e.child_elements().any(|c| {
                            named(c, "landing-content")
                                && c.child_elements().any(|d| {
                                    named(d, "article-content") && named(d, "editorContent")
                                })
                        });
                }
                if token == "container-has-navigation" && named(e, "container") {
                    return !e.descendants().filter_map(ElementRef::wrap).any(|v| {
                        named(v, "container-publication")
                            && v.descendants()
                                .filter_map(ElementRef::wrap)
                                .filter(|p| p.value().name() == "p")
                                .nth(1)
                                .is_some()
                    });
                }
                if token == "promo-post-content" {
                    return !contains_current_post(e);
                }
                if token == "nw_breadcrumb" {
                    return !contains_tag("h1")
                        || !e.child_elements().any(|m| {
                            m.value().name() == "main"
                                && named(m, "top_video_section")
                                && m.descendants()
                                    .filter_map(ElementRef::wrap)
                                    .any(|n| named(n, "video_content"))
                        });
                }
                if token == "container--item--promo" && named(e, "container--item") {
                    return !contains_tag("h1") || !free_article(e);
                }
                if token == "with-navigation"
                    && (named(e, "page")
                        || e.attr("id") == Some("main")
                            && contains_tag("main")
                            && article_access(e, None) != Some(false))
                {
                    return !contains_tag("article");
                }
                if let Some(base) = token.strip_suffix("--with-menu") {
                    return !named(e, base) || NOISE.is_match(base);
                }
            }
            if token == "navigation-content" && e.attr("role") == Some("main") {
                return !contains_tag("article");
            }
            if retry
                && token == "breadcrumb-div"
                && e.value().name() == "div"
                && e.attr("id") == Some(token)
            {
                return !contains_tag("h1");
            }
            if e.value().name() == "div" {
                if token == "video-detail-breadcrumb" {
                    return !contains_tag("main");
                }
                if let Some(prefix) = token.strip_suffix("--with-breadcrumb") {
                    return NOISE.is_match(prefix) || !contains_tag("main");
                }
            }
            // This token already matched NOISE. Only a stripped prefix
            // needs a fresh check (e.g. promo-with-share vs. story-with-share).
            LAYOUT_SUFFIX
                .find(token)
                .is_none_or(|m| NOISE.is_match(&token[..m.start()]))
        })
}

// Some single-post templates label the column beside the sidebar.
fn current_post_column(e: ElementRef) -> bool {
    if e.value().name() == "div"
        && named(e, "blog-single")
        && e.descendants()
            .filter_map(ElementRef::wrap)
            .any(|h| h.value().name() == "h1")
        && e.descendants()
            .filter_map(ElementRef::wrap)
            .filter(|p| p.value().name() == "p" && p.text().flat_map(str::chars).nth(59).is_some())
            .nth(2)
            .is_some()
    {
        return true;
    }
    if e.value().name() == "div"
        && named(e, "main-content")
        && named(e, "main-body-part")
        && e.child_elements().any(|c| named(c, "story-section"))
    {
        return true;
    }
    if e.value().name() != "div"
        || !e
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.child_elements().any(|c| c.value().name() == "aside"))
    {
        return false;
    }
    contains_current_post(e)
}
fn contains_current_post(e: ElementRef) -> bool {
    e.child_elements()
        .filter(|a| a.value().name() == "article" && named(*a, "status-publish"))
        .filter_map(|a| a.attr("id")?.strip_prefix("post-"))
        .any(|id| {
            !id.is_empty()
                && id.bytes().all(|b| b.is_ascii_digit())
                && e.ancestors().filter_map(ElementRef::wrap).any(|b| {
                    b.value().name() == "body"
                        && named(b, "single-post")
                        && b.value()
                            .classes()
                            .any(|c| c.strip_prefix("postid-") == Some(id))
                })
        })
}

fn gallery_item(e: ElementRef) -> bool {
    e.attr("data-index")
        .is_some_and(|i| i.parse::<usize>().is_ok())
        && (named(e, "gallery-item") || named(e, "galleryItem"))
}

// A numbered gallery can distribute the story across separate article tags.
// Group only the editorial captions, leaving controls and cards outside.
fn gallery_body<'a>(e: ElementRef<'a>, pages: &mut HashMap<&'a str, NodeId>) -> Option<NodeId> {
    let mut item = e.parent().and_then(ElementRef::wrap)?;
    if item.value().name() == "figure" {
        item = item.parent().and_then(ElementRef::wrap)?;
    }
    if !gallery_item(item) {
        return None;
    }
    let parent = item.parent()?.id();
    // Advertising breaks can split a gallery across multiple containers.
    Some(
        match item.attr("data-page-url").filter(|url| url.len() > 1) {
            Some(url) => *pages.entry(url).or_insert(item.id()),
            None => parent,
        },
    )
}

// Some pictures use a description in a wrapper beside the image.
fn image_caption(e: ElementRef) -> bool {
    if e.value().name() == "p"
        && e.attr("class").is_some_and(|s| s.contains("story-caption"))
        && e.value().classes().any(|c| c.ends_with("story-caption"))
    {
        return e
            .prev_siblings()
            .find_map(ElementRef::wrap)
            .is_some_and(|img| {
                img.value().name() == "img"
                    && !hidden_control(img)
                    && img.attr("alt").is_some_and(|s| {
                        s.len() >= 40 && normalize(s) == normalize(&e.text().collect::<String>())
                    })
            });
    }
    if e.value().name() == "span" && named(e, "figure-caption") {
        return e
            .prev_siblings()
            .find_map(ElementRef::wrap)
            .is_some_and(|prev| prev.value().name() == "img");
    }
    // Accessible image descriptions can sit several wrappers below the
    // story. Keep these as context only, using the image's explicit ID list.
    if e.value().name() == "p" && named(e, "sr-only") {
        return e.attr("id").is_some_and(|id| {
            e.parent().and_then(ElementRef::wrap).is_some_and(|parent| {
                parent.child_elements().any(|img| {
                    img.value().name() == "img"
                        && img
                            .attr("aria-describedby")
                            .is_some_and(|ids| ids.split_ascii_whitespace().any(|key| key == id))
                        && img.attr("hidden").is_none()
                        && img.attr("aria-hidden") != Some("true")
                        && !img.attr("style").is_some_and(inline_hidden_style)
                })
            })
        });
    }
    // A photo wrapper may repeat the image description inside a labeled span.
    // Require exact agreement and retain only the visible, filtered text.
    if matches!(e.value().name(), "div" | "span")
        && e.attr("class")
            .is_some_and(|c| c.contains("caption") && CAPTION.is_match(c))
    {
        let wrapper = if e.value().name() == "span" {
            e.parent().and_then(ElementRef::wrap)
        } else {
            Some(e)
        };
        if let Some(img) = wrapper
            .and_then(|w| w.prev_siblings().find_map(ElementRef::wrap))
            .and_then(|w| w.child_elements().find(|c| c.value().name() == "img"))
            .and_then(|img| img.attr("alt"))
        {
            if (img.len() >= 40 || named(e, "gallery-caption"))
                && img.trim() == e.text().collect::<String>().trim()
            {
                return true;
            }
        }
    }
    if e.value().name() != "div" {
        return false;
    }
    // The slideshow display repeats the current caption outside the slide
    // list. Keep the display only, leaving inactive slide text filtered.
    if named(e, "slideshow-caption") {
        return e
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| named(p, "caption"));
    }
    if named(e, "caption") {
        return e.child_elements().any(|v| named(v, "slideshow-caption"));
    }
    if named(e, "description") {
        return e
            .ancestors()
            .take(3)
            .filter_map(ElementRef::wrap)
            .any(|parent| named(parent, "picture"));
    }
    named(e, "blank-caption")
        && e.prev_siblings()
            .filter_map(ElementRef::wrap)
            .take(2)
            .any(|p| p.value().name() == "img")
}

// Some pages render the same subscription pitch for two screen sizes.
// Match the whole call to action, never a mention of newsletters in prose.
fn subscription_copies(heading: ElementRef) -> Option<NodeId> {
    let text = heading.text().next()?.trim();
    if !text.starts_with("Sign up for ") || !text.contains("newsletter") {
        return None;
    }
    let desktop = next_element(heading)?;
    let mobile = next_element(desktop)?;
    if desktop.value().name() != "p"
        || mobile.value().name() != "p"
        || !desktop.value().classes().any(|s| s.ends_with("-desktop"))
        || !mobile.value().classes().any(|s| s.ends_with("-mobile"))
    {
        return None;
    }
    let a = desktop.text().collect::<String>();
    let b = mobile.text().collect::<String>();
    (a.contains("subscribers") && a.trim().trim_end_matches('.') == b.trim().trim_end_matches('.'))
        .then_some(mobile.id())
}

// Syndicated continuations can end in ordinary paragraphs of marketing copy.
// Require a second signal and stay within the last section of this panel.
fn continuation_footer(e: ElementRef) -> Option<NodeId> {
    let panel = e.parent().and_then(ElementRef::wrap)?;
    if panel.attr("class") != Some("read-more-wrapper") {
        return None;
    }
    let first = e.text().find(|t| !t.trim().is_empty())?.trim();
    let linked = |node: ElementRef| {
        node.descendants()
            .filter_map(ElementRef::wrap)
            .any(|a| a.value().name() == "a" && a.attr("href").is_some())
    };
    let footer = if heading_tag(e.value().name()) {
        let next = next_element(e)?;
        // A newsletter pitch may include plain prose. Require its linked
        // call to action, divider and reading list, and stop at the list
        // (plus an optional publisher/year credit) if the article resumes.
        if first.ends_with("right now?")
            && next.value().name() == "p"
            && next
                .text()
                .any(|s| s.contains("newsletter") || s.contains("stock report"))
        {
            let mut tail = e.next_siblings().filter_map(ElementRef::wrap).take(12);
            let action = tail.find(|p| p.value().name() != "p" || linked(*p))?;
            // A paragraph implicitly closed by a nested heading can
            // leave an empty paragraph just before the divider.
            let divider =
                tail.find(|p| p.value().name() != "p" || p.text().any(|s| !s.trim().is_empty()))?;
            if !(linked(action) || action.value().name() == "a") || divider.value().name() != "hr" {
                return None;
            }
            let label = tail.find(|p| {
                p.value().name() != "p" || p.text().any(|t| t.trim() == "More reading")
            })?;
            let list = tail.next()?;
            if label.value().name() != "p" || list.value().name() != "ul" || !linked(list) {
                return None;
            }
            let credit = tail.next().filter(|p| {
                p.value().name() == "p"
                    && p.text().any(|s| {
                        s.len() < 80
                            && s.split_whitespace()
                                .last()
                                .is_some_and(|word| matches!(word.parse::<u16>(), Ok(1900..=2099)))
                    })
            });
            return Some(credit.unwrap_or(list).id());
        }
        (first.eq_ignore_ascii_case("what to read next")
            && matches!(next.value().name(), "ul" | "ol")
            && linked(next))
            || (next.value().name() == "p"
                && next.child_elements().next().is_some_and(|label| {
                    label.value().name() == "em"
                        && label
                            .text()
                            .any(|s| s.trim().eq_ignore_ascii_case("(sponsor)"))
                }))
    } else {
        (first.starts_with("This article is general in nature")
            && next_element(e).is_some_and(|p| {
                p.text()
                    .any(|s| s.starts_with("Have feedback on this article?"))
                    && linked(p)
            }))
            || (first.starts_with("Want the latest recommendations")
                && e.child_elements().any(|a| {
                    a.value().name() == "a" && a.text().any(|t| t.contains("free report"))
                }))
    };
    if !footer {
        return None;
    }
    for (index, sibling) in e.next_siblings().filter_map(ElementRef::wrap).enumerate() {
        if index >= 12 || heading_tag(sibling.value().name()) {
            return None;
        }
        if sibling.value().name() == "p"
            && !linked(sibling)
            && !sibling.child_elements().any(|c| c.value().name() == "em")
        {
            return None;
        }
    }
    panel.last_child().map(|n| n.id())
}

// A collapsed panel can be hidden by design, but its control must be visible.
fn hidden_control(e: ElementRef) -> bool {
    hidden_layout(e)
        || e.attr("aria-hidden")
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

fn hidden_layout(e: ElementRef) -> bool {
    e.attr("hidden").is_some()
        || e.attr("inert").is_some()
        || e.attr("style").is_some_and(inline_hidden_style)
}

// Only accept a display toggle tied to the immediately following prose panel.
// Never run the handler or relax the other visibility and access checks.
fn expandable_prose(e: ElementRef) -> bool {
    if matches!(e.attr("id"), Some("articleLock" | "articleFree")) {
        return false;
    }
    let Some(control) = e.prev_siblings().find_map(ElementRef::wrap) else {
        return false;
    };
    if e.child_elements()
        .filter(|p| p.value().name() == "p")
        .nth(1)
        .is_none()
    {
        return false;
    }
    if named(e, "read-more-wrapper")
        && !std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .any(access_marker)
        && !access_marker(control)
        && !hidden_control(control)
        && control.child_elements().any(|b| {
            b.value().name() == "button"
                && !access_marker(b)
                && !hidden_control(b)
                && b.attr("aria-label").is_some_and(|label| {
                    label == "Story Continues"
                        || (!label.trim().is_empty()
                            && named(control, "readmore")
                            && named(b, "readmore-button")
                            && e.attr("data-testid") == Some("read-more")
                            && e.parent().and_then(ElementRef::wrap).is_some_and(|body| {
                                body.attr("data-testid") == Some("article-body")
                            })
                            && normalize(&b.text().collect::<String>()) == label.trim())
                })
        })
    {
        return true;
    }
    let Some(id) = e.attr("id").filter(|s| !s.is_empty()) else {
        return false;
    };
    let Some(click) = control.attr("onclick") else {
        return false;
    };
    click.contains(".style.display")
        && click.contains("block")
        && click.contains("none")
        && (click.contains(&format!("getElementById('{id}')"))
            || click.contains(&format!("getElementById(\"{id}\")")))
}

// A caption-named layout column can contain both the lead image and
// the story. Require an independent matching heading and sustained prose.
fn caption_column(e: ElementRef) -> bool {
    // A video page can place its headline and full program summary in a caption.
    if e.value().name() == "div"
        && e.child_elements().any(|v| v.value().name() == "h1")
        && e.child_elements()
            .any(|p| p.value().name() == "p" && p.text().flat_map(str::chars).nth(149).is_some())
    {
        return true;
    }
    if e.value().name() != "div"
        || !e
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.value().name() == "article" || named(p, "article"))
    {
        return false;
    }
    let mut nodes = e.descendants().filter_map(ElementRef::wrap);
    let Some(title) = nodes
        .find(|v| v.value().name() == "img")
        .and_then(|img| img.attr("alt"))
        .map(str::trim)
        .filter(|s| s.chars().nth(19).is_some())
    else {
        return false;
    };
    if !e
        .prev_siblings()
        .filter_map(ElementRef::wrap)
        .take(3)
        .any(|s| {
            std::iter::once(s).chain(s.child_elements()).any(|h| {
                (h.value().name() == "h1" || heading_tag(h.value().name()))
                    && h.text().collect::<String>().trim() == title
            })
        })
    {
        return false;
    }
    nodes
        .filter(|v| {
            v.value().name() == "p"
                && v.text().flat_map(str::chars).nth(59).is_some()
                && !v
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|a| a.value().name() == "a")
        })
        .nth(1)
        .is_some()
}

fn hidden(
    e: ElementRef,
    in_story: bool,
    segments: &HashSet<&str>,
    retry: bool,
    branding: bool,
) -> bool {
    e.value().name() == "svg" || hidden_except_svg(e, in_story, segments, retry, branding, None)
}

// Preserve explicit line breaks without splitting words at inline formatting.
fn text_with_breaks(e: ElementRef) -> String {
    let mut text = String::new();
    for node in e.descendants() {
        if let Some(t) = node.value().as_text() {
            text.push_str(t);
        } else if node.value().as_element().is_some_and(|e| e.name() == "br") {
            text.push('\n');
        }
    }
    text
}

fn editor_region(wall: ElementRef<'_>) -> Option<ElementRef<'_>> {
    if !named(wall, "wall") || !named(wall, "protected-content") {
        return None;
    }
    wall.parent()
        .and_then(ElementRef::wrap)
        .filter(|p| named(*p, "no-paywall"))
}

// A publisher may reuse the same continuation layout for paid and free
// stories. Only trust a declaration scoped to this article and selector.
fn declared_free_region(region: ElementRef<'_>) -> Option<&str> {
    let article = region
        .parent()
        .and_then(ElementRef::wrap)
        .filter(|e| e.value().name() == "article")?;
    let mut declarations = article
        .child_elements()
        .filter(|e| has_itemprop(*e, "hasPart"));
    let part = declarations.next()?;
    if declarations.next().is_some()
        || std::iter::once(article)
            .chain(article.ancestors().filter_map(ElementRef::wrap))
            .any(|e| restricted_region(e) || visibility_attrs(e).paid_block)
        || visibility_attrs(region).paid_block
        || !matches!(
            part.attr("itemtype"),
            Some("http://schema.org/WebPageElement" | "https://schema.org/WebPageElement")
        )
        || article
            .ancestors()
            .last()?
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|e| access_marker(e) || script_denies_access(e))
        || article
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|e| e.attr("inert").is_some())
    {
        return None;
    }
    let declares = |key: &str, expected: &str| {
        let mut fields = part
            .child_elements()
            .filter(|e| e.value().name() == "meta" && has_itemprop(*e, key));
        fields.next().and_then(|e| e.attr("content")) == Some(expected) && fields.next().is_none()
    };
    if !declares("isAccessibleForFree", "true") || !declares("cssSelector", ".no-paywall") {
        return None;
    }
    let mut bodies = article
        .child_elements()
        .filter(|e| e.value().name() == "meta" && has_itemprop(*e, "articleBody"));
    let text = bodies.next()?.attr("content")?;
    if bodies.next().is_some() || text.trim().is_empty() {
        return None;
    }
    // Normal paragraph scoring can also select a continuation. Validate
    // the editor's prose before making the region eligible for scoring.
    let body = normalize(text);
    let mut confirmed = false;
    for wall in region
        .child_elements()
        .filter(|e| named(*e, "wall") && named(*e, "protected-content"))
    {
        for block in wall.descendants().filter_map(ElementRef::wrap) {
            if restricted_region(block) || visibility_attrs(block).paid_block {
                return None;
            }
            if block.attr("data-block-type") != Some("unstyled") {
                continue;
            }
            let prose = text_with_breaks(block);
            // Publishers can serialize a question and answer with a space
            // between them or concatenate the text nodes without one.
            if !body.contains(&normalize(&prose))
                && !body.contains(&normalize(&block.text().collect::<String>()))
            {
                return None;
            }
            confirmed |= !prose.trim().is_empty();
        }
    }
    confirmed.then_some(text)
}

// Restrict scoring to the panel shared by the headline and the locked
// report. Other columns and trailing lists may be the only substantial
// text on the page, but the caller should retry an empty public preview.
fn restricted_panel(wall: ElementRef) -> Option<NodeId> {
    let panel = wall
        .ancestors()
        .take(4)
        .filter_map(ElementRef::wrap)
        .find(|p| {
            p.descendants()
                .filter_map(ElementRef::wrap)
                .any(|e| e.value().name() == "h1")
        })?;
    if std::iter::once(panel)
        .chain(panel.ancestors().filter_map(ElementRef::wrap))
        .any(hidden_control)
    {
        return None;
    }
    let column = std::iter::once(panel)
        .chain(panel.ancestors().filter_map(ElementRef::wrap))
        .take(3)
        .find(|e| e.value().classes().any(|c| c.starts_with("col-")))?;
    if !column
        .parent()
        .and_then(ElementRef::wrap)
        .is_some_and(|p| named(p, "row"))
    {
        return None;
    }
    let denied = explicit_denial(wall)
        || article_declaration(wall, |item| {
            let part = &item["hasPart"];
            item["isAccessibleForFree"] == false
                && part["@type"] == "WebPageElement"
                && part["isAccessibleForFree"] == false
                && part["cssSelector"] == ".paywall"
        }) == Some(true);
    denied.then_some(panel.id())
}

// Visibility is checked on almost every element. Read unqualified HTML
// attributes together to avoid interning a search key for every condition.
#[derive(Default, Debug, PartialEq)]
struct VisibilityAttrs<'a> {
    declared_promotion: bool,
    withheld: bool,
    paid_block: bool,
    access_flag: bool,
    faq_module: bool,
    class: Option<&'a str>,
    id: Option<&'a str>,
    style: Option<&'a str>,
    role: Option<&'a str>,
    hidden: bool,
    inert: bool,
    aria_hidden: bool,
    article_body: bool,
}

fn visibility_attrs(e: ElementRef<'_>) -> VisibilityAttrs<'_> {
    let mut attrs = VisibilityAttrs::default();
    for (name, value) in &e.value().attrs {
        if !name.ns.is_empty() || name.prefix.is_some() {
            continue;
        }
        match name.local.as_ref() {
            "class" => attrs.class = Some(value),
            "data-ad-slot" => attrs.declared_promotion = true,
            "data-adserver-slot" if !value.trim().is_empty() => {
                attrs.declared_promotion |= ad_blocks::sponsored_slot(e)
            }
            "data-sponsored" => {
                attrs.declared_promotion |=
                    value.trim().eq_ignore_ascii_case("true") || value.trim() == "1";
            }
            "data-private" | "data-draft" | "data-deleted" | "data-members-only" => {
                attrs.withheld |= value.trim().eq_ignore_ascii_case("true") || value.trim() == "1";
            }
            "data-status" => {
                attrs.withheld |= ["private", "draft", "deleted"]
                    .iter()
                    .any(|status| value.trim().eq_ignore_ascii_case(status))
            }
            "data-access" => {
                attrs.access_flag = true;
                attrs.paid_block |= denied_access(value);
            }
            "data-premium" | "data-is-premium" | "data-paid" | "data-paywall" => {
                attrs.access_flag = true;
                attrs.paid_block |= value.eq_ignore_ascii_case("true") || value.as_ref() == "1";
            }
            "data-paywall-wrapper" => attrs.access_flag = true,
            "data-module" => attrs.faq_module = value.as_ref() == "faq",
            "id" => attrs.id = Some(value),
            "role" => attrs.role = Some(value),
            "style" => attrs.style = Some(value),
            "inert" => attrs.inert = true,
            "hidden" => attrs.hidden = true,
            "aria-hidden" => attrs.aria_hidden = value.as_ref().eq_ignore_ascii_case("true"),
            "itemprop" => {
                attrs.article_body = value.split_ascii_whitespace().any(|s| s == "articleBody")
            }
            _ => {}
        }
    }
    attrs
}

#[test]
fn non_story_elements_stay_hidden_during_recovery() {
    let segments = HashSet::new();
    for tag in [
        "nav", "script", "style", "noscript", "iframe", "template", "button", "select", "textarea",
        "datalist", "dialog", "p",
    ] {
        let doc = Html::parse_document(&format!("<body><{tag}></{tag}></body>"));
        let node = doc
            .root_element()
            .descendent_elements()
            .find(|n| n.value().name() == tag)
            .unwrap();
        for retry in [false, true] {
            assert_eq!(
                hidden(node, true, &segments, retry, false),
                tag != "p",
                "{tag}"
            );
        }
    }
}

#[test]
fn visibility_scan_matches_individual_attribute_lookups() {
    let doc = Html::parse_document(
        r#"<section HIDDEN="false" inert role="dialog" id="paywall" class="panel"
            style="display:none" itemprop="description articleBody" aria-hidden="true" data-module="faq">
            <span aria-hidden="false" aria-hidden="true" itemprop="articleBodyExtra" data-private="true"></span>
            <p data-status=" Draft " data-deleted="false" data-sponsored="TRUE"></p>
            <p data-ad-slot="4" data-sponsored="0"></p>
            <svg><g xml:id="unrelated" xlink:href="other" /></svg>
            <p data-paid="true" data-access="premium" data-hidden data-role="menu" id="" class="">Text</p>
        </section>"#,
    );
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
    {
        assert_eq!(
            visibility_attrs(e),
            VisibilityAttrs {
                class: e.attr("class"),
                id: e.attr("id"),
                style: e.attr("style"),
                role: e.attr("role"),
                declared_promotion: e.attr("data-ad-slot").is_some()
                    || e.attr("data-sponsored")
                        .is_some_and(|s| s.trim() == "1" || s.trim().eq_ignore_ascii_case("true")),
                withheld: e.attr("data-status").is_some_and(|v| matches!(
                    v.trim().to_ascii_lowercase().as_str(),
                    "private" | "draft" | "deleted"
                )) || [
                    "data-private",
                    "data-draft",
                    "data-deleted",
                    "data-members-only"
                ]
                .iter()
                .any(|k| e
                    .attr(k)
                    .is_some_and(|s| s.trim() == "1" || s.trim().eq_ignore_ascii_case("true"))),
                access_flag: [
                    "data-access",
                    "data-is-premium",
                    "data-paywall-wrapper",
                    "data-premium",
                    "data-paid",
                    "data-paywall"
                ]
                .iter()
                .any(|k| e.attr(k).is_some()),
                paid_block: e.attr("data-access").is_some_and(denied_access)
                    || [
                        "data-premium",
                        "data-is-premium",
                        "data-paid",
                        "data-paywall"
                    ]
                    .iter()
                    .any(|k| e
                        .attr(k)
                        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))),
                hidden: e.attr("hidden").is_some(),
                inert: e.attr("inert").is_some(),
                aria_hidden: e
                    .attr("aria-hidden")
                    .is_some_and(|v| v.eq_ignore_ascii_case("true")),
                article_body: article_body(e),
                faq_module: e.attr("data-module") == Some("faq"),
            }
        );
    }
}

// A long bibliography can outscore the preceding report. Require a
// separate block, repeated literal URL citations, and prose before it.
fn trailing_bibliography(list: ElementRef) -> bool {
    if !list
        .prev_siblings()
        .find_map(ElementRef::wrap)
        .is_some_and(|e| e.value().name() == "hr")
        || next_element(list).is_some()
    {
        return false;
    }
    let cited = list
        .child_elements()
        .filter(|li| {
            li.value().name() == "li"
                && li.child_elements().any(|a| {
                    a.value().name() == "a"
                        && a.attr("href").is_some_and(|href| {
                            href.starts_with("https://")
                                && a.text().next().is_some_and(|text| text.trim() == href)
                        })
                })
        })
        .nth(2)
        .is_some();
    cited
        && list
            .ancestors()
            .filter_map(ElementRef::wrap)
            .take(2)
            .any(|wrapper| {
                wrapper
                    .prev_siblings()
                    .find_map(ElementRef::wrap)
                    .is_some_and(|previous| {
                        previous
                            .descendent_elements()
                            .filter(|node| {
                                node.value().name() == "p"
                                    && node.text().flat_map(str::chars).nth(39).is_some()
                            })
                            .nth(2)
                            .is_some()
                    })
            })
}

// A free newsletter can reuse a publication's paid article template.
// Only trust the owning article's explicit category on its direct body.
// Leave all other visibility and access checks in force.
fn free_newsletter_body(e: ElementRef) -> bool {
    e.value().name() == "div"
        && e.value().attrs().count() == 1
        && e.value()
            .classes()
            .all(|c| matches!(c, "entry-content" | "paid-content"))
        && named(e, "entry-content")
        && e.ancestors()
            .filter_map(ElementRef::wrap)
            .all(|n| !unrelated_detail(n) && !named(n, "recommendations"))
        && e.parent().and_then(ElementRef::wrap).is_some_and(|a| {
            a.value().name() == "article"
                && named(a, "hentry")
                && named(a, "category-free-newsletter")
                && a.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|m| m.value().name() == "main")
        })
}

// A free template does not make its nested subscriber sections public.
fn restricted_newsletter_section(e: ElementRef, attrs: &VisibilityAttrs) -> bool {
    (attrs.inert
        || attrs.access_flag
        || attrs.class.is_some_and(|c| {
            c.contains("subscriber-only")
                || c.contains("premium-content")
                || c.contains("locked")
                || c.contains("paywall")
        }))
        && unrelated_detail(e)
        && e.ancestors()
            .filter_map(ElementRef::wrap)
            .any(|a| named(a, "paid-content") && free_newsletter_body(a))
}

// Some headline feeds use clickable spans instead of links. Require an
// explicit news column and a navigation target in every row.
fn headline_feed(table: ElementRef) -> bool {
    if !table.child_elements().any(|head| {
        head.value().name() == "thead"
            && head
                .child_elements()
                .flat_map(|row| row.child_elements())
                .any(|cell| cell.value().name() == "th" && cell.attr("data-name") == Some("News"))
    }) {
        return false;
    }
    let mut count = 0;
    for group in table.child_elements() {
        match group.value().name() {
            "thead" => continue,
            "tbody" => (),
            _ => return false,
        }
        for row in group.child_elements() {
            if !row
                .child_elements()
                .flat_map(|cell| cell.child_elements())
                .any(|target| {
                    target.value().name() == "span"
                        && named(target, "href")
                        && target.attr("data-nid").is_some_and(|id| !id.is_empty())
                })
            {
                return false;
            }
            count += 1;
        }
    }
    count >= 2
}

// A carousel can repeat its headlines as buttons outside the slides.
// Require a numbered slide action and a heading as the only element.
fn slide_control(heading: ElementRef) -> bool {
    let Some(parent) = heading.parent().and_then(ElementRef::wrap) else {
        return false;
    };
    let Some((action, arg)) = parent.attr("onclick").and_then(|v| v.split_once('(')) else {
        return false;
    };
    let action = action.trim();
    (action == "slide" || action.ends_with("Slide") || action.ends_with("_slide"))
        && arg
            .trim()
            .trim_end_matches(';')
            .strip_suffix(')')
            .is_some_and(|n| n.trim().parse::<u32>().is_ok())
        && parent.child_elements().nth(1).is_none()
}

fn hidden_except_svg(
    e: ElementRef,
    in_story: bool,
    segments: &HashSet<&str>,
    retry: bool,
    branding: bool,
    layout: Option<&layout_recovery::Page<'_>>,
) -> bool {
    let tag = e.value().name();
    if (tag == "table" && headline_feed(e)) || (heading_tag(tag) && slide_control(e)) {
        return true;
    }
    // These elements cannot be article prose, even inside a story or on
    // retry. Recovery helpers also rely on this check for ancestors.
    if matches!(
        tag,
        "nav"
            | "script"
            | "style"
            | "noscript"
            | "iframe"
            | "template"
            | "button"
            | "select"
            | "textarea"
            | "datalist"
            | "dialog"
    ) {
        return true;
    }
    let attrs = visibility_attrs(e);
    // A page-level subscription flag can surround the public lead, too.
    // Filter individual paid blocks and ad slots before scoring.
    if attrs.declared_promotion
        || attrs.withheld
        || owner_layout::separate_panel(e, &attrs, !segments.is_empty())
        || (tag == "article" && (attrs.paid_block
            || (named(e, "related") && !layout.is_some_and(|page| page.owns_story(e)))))
        || (tag == "p" && attrs.class.is_some_and(|class| owner_layout::print_notice(e, class)))
        // Only a legal or consent dialog is safe to discard solely from
        // its modal identifier. Some readers display a story in a modal.
        || (tag == "div"
            && attrs.class.is_some_and(|s| s.contains("remodal"))
            && named(e, "remodal")
            && data_attr(e, "data-remodal-id").is_some_and(|name| {
                name.split(['-', '_']).any(|word| matches!(word,
                    "terms" | "policy" | "policies" | "consent" | "privacy" | "legal"
                    | "politicas" | "privacidad" | "cookies"))
            })
            && e.attr("aria-hidden") != Some("false")
            && e.attr("data-state") != Some("open")
            && attrs.style.is_none()
            && !named(e, "is-opened")
            && !e
                .descendants()
                .filter_map(ElementRef::wrap)
                .any(|c| matches!(c.value().name(), "article" | "main") || article_body(c)))
        || body_placement::slot(e)
        || ad_blocks::supplement(e, attrs.class)
        || restricted_newsletter_section(e, &attrs)
        || (!matches!(tag, "html" | "body" | "article")
            && (attrs.paid_block
                || attrs.class.is_some_and(|c| {
                    (c.contains("-only")
                        && c.split_ascii_whitespace()
                            .any(|token| matches!(token, "subscriber-only" | "subscription-only")))
                        || c.contains("paid-content")
                            && named(e, "paid-content")
                            && !free_newsletter_body(e)
                })))
    {
        return true;
    }
    if tag == "figure" && report_figures::supplemental_figure(e) {
        return true;
    }
    if tag == "article"
        && e.ancestors()
            .filter_map(ElementRef::wrap)
            .take_while(|n| n.value().name() != "main")
            .any(|a| {
                a.value().name() == "footer"
                    || (a.value().name() == "aside" && segments.is_empty())
                    || (a.value().name() == "form"
                        && !web_forms_page(a)
                        && !inert_page_form(a)
                        && !reading::form(a))
            })
    {
        return true;
    }
    if tag == "h3" && report_figures::excluded_callout(e) {
        return true;
    }
    // Treat a disabled chart as a unit. Its long labels can otherwise
    // survive as ordinary prose even when the summary is unavailable.
    if tag == "div"
        && attrs.class.is_some_and(|c| c.contains("stats-container"))
        && named(e, "stats-container")
        && e.descendants()
            .filter_map(ElementRef::wrap)
            .any(|n| n.attr("inert").is_some())
    {
        return true;
    }
    // Subscription offers may advertise other reports using nested article
    // cards. Leave the publisher's public preview outside those cards intact.
    if tag == "article"
        && e.ancestors()
            .take(8)
            .filter_map(ElementRef::wrap)
            .any(|a| named(a, "paywall"))
        && e.descendants().filter_map(ElementRef::wrap).any(|p| {
            p.value().name() == "p"
                && p.value()
                    .classes()
                    .any(|c| c == "teaser" || c.ends_with("-teaser"))
        })
    {
        return true;
    }
    if tag == "section" && named(e, "shuffle-videos") && named(e, "carousel") {
        return true;
    }
    // These structures have their own ownership and publication checks.
    // Let their dedicated readers select the public text before any offer
    // or related story inside the same container can win generic scoring.
    if tag == "div"
        && attrs.class.is_some_and(|s| {
            s.contains("-ad-con") && public_previews::column_grid(e)
                || !branding
                    && s.contains("ads-branding")
                    && e.value().classes().any(|c| BRANDING.is_match(c))
                    && e.descendent_elements().any(|n| {
                        n.attr("data-info").is_some_and(|s| s.contains("premium"))
                            || n.attr("data-e-data-layer-trigger-payload-value")
                                .is_some_and(|s| s.contains("premium"))
                            || n.value()
                                .classes()
                                .any(|c| c.ends_with("body--access-wall"))
                    })
        })
    {
        return true;
    }
    if tag == "div" && !attrs.article_body && owner_layout::supplement(e, &attrs) {
        return true;
    }
    if tag == "div"
        && attrs.class.is_some_and(|s| s.starts_with("similar-"))
        && e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| named(p, "views-row"))
        && e.child_elements().any(|c| named(c, "article-container"))
    {
        return true;
    }
    if tag == "div"
        && attrs.id.is_some_and(|id| id.contains("MoreStoriesCard"))
        && e.descendants()
            .filter_map(ElementRef::wrap)
            .filter(|a| a.value().name() == "a" && a.attr("href").is_some())
            .nth(1)
            .is_some()
    {
        return true;
    }
    if tag == "div" && named(e, "dialog") && named(e, "dialog-article-feedback") {
        return true;
    }
    if in_story
        && (tag == "header" || attrs.class == Some("author-card"))
        && e.parent().and_then(ElementRef::wrap).is_some_and(|a| {
            a.value().name() == "article"
                && a.attr("id") == Some("article-body")
                && a.child_elements().any(|d| named(d, "article-prose"))
        })
    {
        return true;
    }
    (tag == "label" && e.attr("for").is_some()
        && !(has_itemprop(e, "name") && e.parent().and_then(ElementRef::wrap)
            .is_some_and(|q| q.attr("itemtype") == Some("https://schema.org/Question"))))
        || (tag == "div"
            && e.value().classes().any(|c| c.ends_with("-headline-widget"))
            && e.child_elements().any(|h| h.value().name() == "header"
                && h.child_elements().any(|a| a.attr("href").is_some())))
        || (tag == "section" && attrs.article_body && access_marker(e))
        || (tag == "div" && (attrs.class == Some("application-widget")
            || attrs.class == Some("copy-blocker")
            || attrs.class.is_some_and(|c| c.contains("cons-pay-title")) && named(e, "cons-pay-title")))
        || (tag == "div" && named(e, "reporter_wrap")
            && e.text().any(|text| text.contains('@')))
        || (tag == "div" && attrs.class.is_some_and(|c| c.contains("rmp-widgets-container")) && named(e, "rmp-widgets-container"))
        || (tag == "header" && named(e, "experiencefragment")
            && e.ancestors().filter_map(ElementRef::wrap).any(|p| named(p,"page-article")))
        || (tag == "div" && attrs.class.is_some_and(|c| c.contains("subscription")) && named(e, "subscription")
            && e.prev_siblings().filter_map(ElementRef::wrap)
                .any(|s| s.attr("id") == Some("MembersOnlyCaution")))
        || (tag == "div" && named(e, "paywalled-content")
            && (article_declaration(e, |item| item["isAccessibleForFree"] == true
                && item.get("hasPart").is_none()) != Some(true)
                || e.ancestors().last().is_some_and(|root| root.descendants()
                    .filter_map(ElementRef::wrap).any(access_marker))))
        || (tag == "div" && editor_region(e).is_some_and(|p| declared_free_region(p).is_none()))
        || (attrs.inert
            && named(e, "--blurredContent")
            && id_or_class(e).any(|v| RESTRICTED.is_match(v)))
        || (attrs.hidden
            && !(tag == "div" && attrs.id.is_some_and(|id| segments.contains(id))))
        || (!segments.is_empty() && e.value().classes().any(|s| s.ends_with("_infiniteList")))
        || attrs.aria_hidden
        // An accessible hint following visible link text (e.g. opens in a new tab).
        || (tag == "span" && named(e, "sr-only")
            && e.parent().and_then(ElementRef::wrap).is_some_and(|p| p.value().name() == "a" && p.attr("target") == Some("_blank"))
            && e.prev_siblings().any(|n| n.value().as_text().is_some_and(|t| !t.trim().is_empty())))
        || (tag == "p" && attrs.id.is_some() && named(e, "sr-only") && !image_caption(e))
        || (!segments.is_empty() && named(e, "accordion-wrapper"))
        || attrs.role.is_some_and(|role| {
            if role == "contentinfo"
                && tag == "article"
                && e.child_elements().any(|v| named(v, "article-body"))
            {
                return false;
            }
            if role == "navigation"
                && tag == "div"
                && (owner_layout::story_layout(e, role) || named(e, "site")
                && e.descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|v| v.value().name() == "main" && named(v, "site-main")))
            {
                return false;
            }
            if role == "dialog"
                && !segments.is_empty()
                && tag == "aside"
                && named(e, "news-reader")
                && e.attr("data-state") == Some("open")
                && e.child_elements()
                    .any(|a| a.value().name() == "article" && named(a, "news-reader__body"))
            {
                return false;
            }
            matches!(
                role.split_ascii_whitespace().next(),
                Some(
                    "navigation"
                        | "banner"
                        | "contentinfo"
                        | "search"
                        | "dialog"
                        | "alertdialog"
                        | "menu"
                        | "menubar"
                )
            )
        })
        // Some sites mask the entire document while styles load. A local
        // visibility rule still hides its section, including paid continuations.
        || (attrs.style.is_some_and(|style| if matches!(tag,"html"|"body") {
            inline_display_none(style) && !(tag == "body" && reveals_post_on_ready(e))
        } else {
            let (none, invisible) = inline_visibility(style);
            none || invisible && !(matches!(tag,"div"|"platform-shell") && masked_layout(e))
        }) && !(in_story && matches!(tag,"div"|"section") && expandable_prose(e)))
        || (!matches!(tag, "article" | "main" | "body" | "html")
            && !attrs.article_body
            && (
                // Related cards may contain unlinked summaries below their links.
                (tag == "ul"
                    && e.parent()
                        .and_then(ElementRef::wrap)
                        .is_some_and(|p| named(p, "notPrint"))
                    && e.child_elements().all(|li| {
                        li.value().name() == "li"
                            && li
                                .descendants()
                                .filter_map(ElementRef::wrap)
                                .any(|a| a.value().name() == "a")
                    }))
                    || (tag == "ol" && (trailing_bibliography(e) || report_outline::outline(e)))
                    || (tag == "div" && attrs.class.is_some_and(|class| class.contains("-panel")) && report_outline::directory_panel(e))
                    || (tag == "div"
                        && (named(e, "consentModule")
                            || named(e, "prompt-to-accept")
                            || matches!(
                                attrs.id,
                                Some("accept-cookies" | "cookieConsentModal" | "dialog-modal")
                            )))
                    // Keep a faded teaser only when the subscription boundary is explicit.
                    || (tag == "section" && ((named(e, "paywall")
                        && e.child_elements().any(|child| named(child, "notify-box")))
                        || (named(e, "fade-text") && next_element(e).is_some_and(|next| named(next, "paywall")
                            && !(next.value().classes().any(|v| v == "paywall")
                                && next.child_elements().any(|c| named(c, "notify-box"))
                                && outside_paywall(e))))))
                    || (tag=="div" && e.value().classes().any(|v|matches!(v,"ignore-speechify"|"bg-card-bg-default")) && e.parent().and_then(ElementRef::wrap).is_some_and(|p|named(p,"article__content")))
                    || matches!(attrs.id,Some("recommended-article-stream" | "loginPanel"))
                    || data_attr(e, "data-element-id") == Some("inline_related_content")
                    || e.value().classes().any(|class| {
                        matches!(
                            class,
                            "vjs-no-js"
                                | "wall__paywall" | "article-sidebar-box"
                                | "register-login-info" | "js-article-login" | "article-paywall__unpaid" | "tooltip_text"
                                | "NewsNet_foot_cont" | "ai_explain_body" | "ai-explain-body" | "paywallcont" | "loginPanel"
                                | "articleCopyright"
                                | "elementor-location-popup"
                                | "k2ItemsBlock" | "itemContentFooter"
                                | "tmd-articleMetas__desktop"
                                | "pum-overlay" | "affiliate-ribbon"
                                | "headerPatreon"
                                | "mvp-post-add-story"
                                | "detailsAside"
                        ) || (class == "itemImageBlock" && e.parent().and_then(ElementRef::wrap)
                            .is_some_and(|a| named(a, "itemBody")))
                            || (class == "keypoint-lists" && e.ancestors().take(5)
                            .filter_map(ElementRef::wrap).any(|a| named(a, "detail")
                                && a.child_elements().any(|c| c.attr("id") == Some("paragraph-1"))))
                            || (tag == "section" && class.contains("_copyRight_")
                                && owner_layout::copyright_notice(e))
                            || class.starts_with("styles_logoFooterText__")
                            || (class == "m-login"
                                && (e.child_elements().any(|child| named(child, "m-login__merit-wrap"))
                                    || e.child_elements().any(|child| named(child, "m-login__precautions"))
                                        && e.child_elements().any(|child| named(child, "m-login__message"))))
                            // A top-news section may be the page layout. Only the
                            // list of other posts is evidence of recommendations.
                            || (class == "post_list"
                                && e.parent().and_then(ElementRef::wrap)
                                    .is_some_and(|parent| named(parent, "section_topnews")))
                            || class.starts_with("CountryLatestArticles_container__")
                            || class.ends_with("_liveblogTimeline__updates")
                            || (class == "u-tips" && e.text().any(|s| s.contains("特别提醒")))
                    })
                    || promotional_callout(e)
                    || comment_policy(e)
                    || id_or_class(e).any(|v| {
                        noise(e, v, retry, branding, layout)
                            || (CAPTION.is_match(v)
                                && !(tag == "aside" && in_story)
                                && !matches!(tag, "figure" | "figcaption" | "caption")
                                && !e.ancestors().take(2).filter_map(ElementRef::wrap).any(|p| p.value().name() == "figcaption")
                                && !image_caption(e)
                                && !caption_column(e)
                                && !(named(e, "text-start")
                                    && e.child_elements().any(|v| named(v, "article_post")))
                                && !(retry && named(e, "detail-body") && reading::region(e))
                                && v.split_ascii_whitespace().any(|t| {
                                    CAPTION.is_match(t)
                                        && !(t == "flw-article-image-caption" && widget_catalog(e))
                                        && !layout_variable(t)
                                        && !(retry
                                            && t == "post-caption"
                                            && in_story
                                            && e.child_elements().any(|c| named(c, "post-entry"))
                                            && e.descendants()
                                                .filter_map(ElementRef::wrap)
                                                .any(|c| c.value().name() == "h1"))
                                }))
                            || v.split_ascii_whitespace().any(|x| {
                                x.eq_ignore_ascii_case("sidebar") && !current_post_column(e)
                            })
                    })
            ))
}

// ASP.NET Web Forms wraps the page in a single postback form.
// Let ordinary prose compete for selection without a semantic score boost.
fn web_forms_page(form: ElementRef) -> bool {
    // Some publishing systems wrap the news column in a form without controls.
    if form.attr("action").is_none()
        && form.attr("method").is_none()
        && form.descendants().filter_map(ElementRef::wrap).any(|e| {
            named(e, "v_news_content")
                && (e
                    .parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|p| named(p, "art-body"))
                    || e.descendants()
                        .filter_map(ElementRef::wrap)
                        .filter(|p| {
                            p.value().name() == "p"
                                && p.text().flat_map(str::chars).nth(8).is_some()
                        })
                        .nth(1)
                        .is_some())
        })
        && !form
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|e| matches!(e.value().name(), "input" | "button" | "select" | "textarea"))
    {
        return true;
    }
    let view_state = |input: ElementRef| {
        input.value().name() == "input"
            && input.attr("type") == Some("hidden")
            && input.attr("name") == Some("__VIEWSTATE")
    };
    form.attr("method")
        .is_some_and(|m| m.eq_ignore_ascii_case("post"))
        && form.child_elements().any(|child| {
            view_state(child)
                || (child.value().name() == "div"
                    && child.child_elements().any(view_state)
                    && (named(child, "aspNetHidden") || legacy_postback_state(form, child)))
        })
}

// Older Web Forms pages put their postback fields in an unlabelled block.
// Require the full signature before letting the page's visible prose compete.
fn legacy_postback_state(form: ElementRef, state: ElementRef) -> bool {
    if state.attr("class").is_some()
        || restricted_region(form)
        || !form
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.value().name() == "body")
    {
        return false;
    }
    let mut target = false;
    let mut argument = false;
    for field in state.child_elements() {
        if field.value().name() != "input" || field.attr("type") != Some("hidden") {
            return false;
        }
        match field.attr("name") {
            Some("__EVENTTARGET") => target = true,
            Some("__EVENTARGUMENT") => argument = true,
            _ => {}
        }
    }
    target
        && argument
        && state.text().all(|s| s.trim().is_empty())
        && form
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|node| node.value().name() == "h1")
}

// Legacy templates sometimes wrap the whole document in an inert form.
// Only consider these on the restricted-content-checked retry.
fn inert_page_form(form: ElementRef) -> bool {
    if !form
        .parent()
        .and_then(ElementRef::wrap)
        .is_some_and(|p| p.value().name() == "body")
        || !form
            .attr("method")
            .is_some_and(|m| m.eq_ignore_ascii_case("get") || m.eq_ignore_ascii_case("post"))
    {
        return false;
    }
    let mut headline = false;
    for node in form.descendants().filter_map(ElementRef::wrap) {
        match node.value().name() {
            "input" | "textarea" | "select" | "button" => return false,
            "h1" => headline = true,
            _ => {}
        }
    }
    headline
}

// A form, footer or aside may wrap a whole story. Only re-enter
// its explicit story regions, keeping surrounding boilerplate out of scoring.
// A caption aside inside a story can carry editorial context with its image.
fn story_region(e: ElementRef, in_story: bool) -> bool {
    matches!(e.value().name(), "article" | "main")
        || article_body(e)
        || (e.value().name() == "aside" && in_story && id_or_class(e).any(|v| CAPTION.is_match(v)))
        || id_or_class(e)
            .flat_map(str::split_ascii_whitespace)
            .any(|v| v.eq_ignore_ascii_case("transcript") || v.eq_ignore_ascii_case("slideshow"))
}

struct Block {
    id: NodeId,
    text: InlineText,
    linked: usize,
    unlinked_bytes: usize,
    list_continues: bool,
    heading_tag: bool,
    paragraph_tag: bool,
    fragmented: bool,
    list_item: bool,
    linked_heading: bool,
    sentence_before_link: bool,
    labeled_map: bool,
    introduces_quote: bool,
    prose_group: Option<NodeId>,
    semantic: bool,
    article: Option<NodeId>,
    body: Option<NodeId>,
    suppressed: bool,
    status: bool,
    pullquote: bool,
    slide: bool,
    heading: Option<String>,
    paragraph: bool,
    caption: bool,
    chart_row: bool,
    supplement: bool,
    table_text: bool,
    image_credit: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum EdgeLabel {
    Opening,
    Closing,
    Either,
}

struct Passage {
    chart_row: bool,
    supporting_list_item: bool,
    article: Option<NodeId>,
    body: Option<NodeId>,
    paragraph: bool,
    id: NodeId,
    unlinked: bool,
    edge_label: Option<EdgeLabel>,
    prose_group: Option<NodeId>,
    text: String,
    groups: Vec<NodeId>,
    scoring_levels: usize,
    score: usize,
    stopword_hits: usize,
    sentence: bool,
}

fn directory_url(text: &str) -> bool {
    text.split_once(':').is_some_and(|(label, url)| {
        matches!(label, "HP" | "Website" | "URL")
            && (url.trim_start().starts_with("https://") || url.trim_start().starts_with("http://"))
    })
}

fn redundant_span_break(br: ElementRef<'_>, span: ElementRef<'_>) -> bool {
    br.next_siblings()
        .chain(span.next_siblings())
        .find(|n| {
            n.value().is_element() || n.value().as_text().is_some_and(|t| !t.trim().is_empty())
        })
        .is_none_or(|n| n.value().as_element().is_some_and(|el| el.name() == "br"))
}

// U+06D4 ends Urdu sentences, including short closing paragraphs.
const SENTENCE_ENDS: [char; 9] = ['.', '!', '?', '。', '！', '？', '؟', '۔', '।'];

fn finish(b: &mut Block, parents: &[Block], words: &Words, passages: &mut Vec<Passage>) {
    let raw = std::mem::take(&mut b.text);
    // A linked entity name may be the only identifier for a table row.
    let table_paragraph = b.paragraph_tag && b.table_text && raw.raw().len() <= 180;
    let supplement = std::mem::take(&mut b.table_text) || b.supplement || b.status;
    let linked = std::mem::take(&mut b.linked);
    let unlinked_bytes = std::mem::take(&mut b.unlinked_bytes);
    // Rank or date plus a link is still an index. Compare text on both
    // sides without indentation. If prose follows the anchor, keep
    // ordinary paragraph scoring (the link may identify a company).
    let list_continues = std::mem::take(&mut b.list_continues);
    let link_heavy = if b.list_item && !list_continues {
        linked > unlinked_bytes
    } else {
        linked > raw.raw().len() / 2 || (b.heading_tag && linked != 0 && unlinked_bytes == 0)
    };
    let linked_heading = std::mem::take(&mut b.linked_heading);
    let introduces_quote = std::mem::take(&mut b.introduces_quote);
    let sentence_before_link = std::mem::take(&mut b.sentence_before_link);
    let labeled_map = std::mem::take(&mut b.labeled_map);
    if raw.raw().is_empty() {
        return;
    }
    let text = normalize(raw.raw());
    if b.paragraph_tag
        && linked > 0
        && (text.starts_with("Abonnieren Sie unsere ") || text.starts_with("Subscribe to our "))
        && notice_only(&text)
    {
        return;
    }
    if b.paragraph_tag
        && (link_heavy || text.ends_with(':'))
        && text.split_once(':').is_some_and(|(label, rest)| {
            (rest.is_empty() || link_heavy)
                && (label.eq_ignore_ascii_case("also read")
                    || label.eq_ignore_ascii_case("related"))
        })
    {
        return;
    }
    let len = text.chars().count();
    let sentence_end = text.ends_with(SENTENCE_ENDS);
    let edge_label = if b.paragraph_tag
        && link_heavy
        && unlinked_bytes >= 60
        && sentence_end
        && !text.to_ascii_lowercase().contains("newsletter")
        && !text.to_ascii_lowercase().contains("subscribe")
    {
        if b.body.is_some() && sentence_before_link {
            Some(EdgeLabel::Either)
        } else {
            Some(EdgeLabel::Closing)
        }
    } else if b.paragraph_tag
        && len <= 100
        && (link_heavy || text.starts_with("-- ") || text.starts_with("— "))
    {
        let key = text.to_ascii_lowercase();
        if link_heavy
            && ((unlinked_bytes == 2 && key.starts_with("by "))
                || (sentence_before_link && sentence_end)
                // A dated opening sentence can link most of its subject.
                || (b.body.is_some() && sentence_end && unlinked_bytes >= 16 && text.split_whitespace().take(3).any(|w|w.len()==4 && w.bytes().all(|c|c.is_ascii_digit()))))
        {
            Some(EdgeLabel::Opening)
        } else if (link_heavy && key.starts_with("[via ") && key.ends_with(']'))
            // The linked subject may be longer than the availability notice.
            // Keep only a closing sentence with prose outside the link.
            || (link_heavy && unlinked_bytes >= 20 && key.ends_with(" is available online."))
            || (linked == 0 && signed_credit(&key))
        {
            Some(EdgeLabel::Closing)
        } else {
            None
        }
    } else {
        None
    };
    // Link-heavy sentences and headings may support prose in the selected region.
    // Never let those links increase its score.
    // Neutral legal citations often link the entire case name and judgment number.
    static CITATION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\bv\.? .+ \[[0-9]{4}\] [A-Z]{2,8} [0-9]+(?: \([A-Za-z]+\))?$").unwrap()
    });
    // A fully linked offer can carry the only price. Require an amount
    // followed by a separate action, not just a headline containing a number.
    static OFFER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:[$€£¥][0-9][0-9,.]*|[0-9][折元])[^。！？!?]{0,16}[👉｜！].+").unwrap()
    });
    // Within a list, a separate link can describe a plan or quantify reviews.
    // Generic booking links between entries have already been discarded.
    static OFFER_DETAIL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:｜[^👉｜]{6,}👉|[0-9]人(?:好評|推薦|評價)[^！]{0,6}！).+").unwrap()
    });
    let follows_offer = || {
        passages.last().is_some_and(|p| {
            !p.unlinked
                && p.groups
                    .first()
                    .is_some_and(|id| parents.last().is_some_and(|b| b.id == *id))
                && p.text.starts_with('👉')
                && p.text.contains('｜')
        })
    };
    let supporting_list_item = link_heavy && list_continues && b.article.is_some() && sentence_end;
    let linked_context = b.status
        || link_heavy
            && (linked_heading || table_paragraph
            // A linked issuer with a short quoted price can belong to the
            // selected story. A competing list of offers cannot outscore it.
            || supporting_list_item
            // An event address can be entirely linked to a map.
            || labeled_map && len <= 180 && text.bytes().any(|b| b.is_ascii_digit())
            || b.paragraph_tag && directory_url(&text)
            || b.paragraph_tag && text.contains('[') && CITATION.is_match(&text)
            // A bare source URL can outweigh the complete sentence it cites.
            || b.paragraph_tag && sentence_before_link && unlinked_bytes >= 60
                && text.split_whitespace().next_back().is_some_and(|s|
                    s.starts_with("https://") || s.starts_with("http://"))
            || b.paragraph_tag && b.semantic && (introduces_quote
                // Linked list entries can carry the only price or pass details.
                || unlinked_bytes == 0 && len <= 80
                    && (OFFER.is_match(&text) || follows_offer() && OFFER_DETAIL.is_match(&text))
                || text.starts_with("• ") && unlinked_bytes >= 12
                || text.starts_with('👉') && text.contains(['｜', '$']) && len >= 12)
            // An introductory sentence can end with a colon and lead into
            // a short list whose first reason links to an external source.
            || b.list_item && unlinked_bytes >= 9 && len >= 20
                && text.starts_with(char::is_lowercase)
                && passages.last().is_some_and(|prev| {
                    prev.article == b.article && prev.paragraph && prev.unlinked
                        && prev.text.len() >= 80 && prev.text.ends_with(':')
                })
            // Dated timeline entries can link every word except the separator.
            // Keep them only as context, never as scoring evidence.
            || b.list_item && unlinked_bytes >= 48 && text.contains('。')
                && text.contains("[PDF") && text.ends_with(']')
            || b.semantic && b.list_item && unlinked_bytes >= 3
                && len >= 20 && text.contains(" — ")
                && text.as_bytes().get(..4).is_some_and(|v| v.iter().all(u8::is_ascii_digit))
            || b.heading_tag && unlinked_bytes > 0
            || b.paragraph_tag
                && sentence_end
                && (unlinked_bytes >= 24
                    || len >= 90 && text.ends_with('.')
                        && text.split_whitespace().nth(13).is_some()
                        && !text.to_ascii_lowercase().starts_with("read more")
                    || unlinked_bytes >= 16
                        && b.semantic
                        && !text.to_ascii_lowercase().starts_with("read more"))
            || b.paragraph_tag
                && (sentence_end && b.supplement && len >= 140
                    || text.ends_with(':') && unlinked_bytes >= 40 && len >= 90)
            || edge_label.is_some());
    if link_heavy && !linked_context {
        return;
    }
    let detail = !b.paragraph
        && linked == 0
        && len < 40
        && ((sentence_end
            && (text.starts_with("- ")
                || (text.starts_with(char::is_lowercase)
                    && passages.last().is_some_and(|prior| {
                        prior.article == b.article && !prior.sentence && prior.score > 0
                    }))))
            || (text.starts_with("($") && text.contains(" = ") && text.ends_with(')'))
            // A short dated label is context, never an independent body.
            || b.semantic && b.article.is_some() && text.split_once(": ").is_some_and(|(key,value)| {
                key.contains(' ') && key.chars().all(|c| c.is_alphabetic() || c==' ')
                    && value.split_whitespace().next_back().is_some_and(|year|
                        year.len()==4 && year.parse::<u16>().is_ok_and(|v| (1900..=2100).contains(&v)))
                    && value.bytes().filter(u8::is_ascii_digit).count()>=5
            }));
    let compact_prose = b.paragraph_tag
        && len >= 6
        && text
            .chars()
            .any(|c| matches!(c, 'ぁ'..='ヿ' | '一'..='鿿' | '가'..='힣'));
    let short_sentence = b.semantic && b.paragraph && len >= 2 && (sentence_end || compact_prose);
    // Long chart descriptions can include short linked references.
    let references = b.paragraph_tag
        && (b.chart_row || parents.last().is_some_and(|p| p.chart_row))
        && len >= 120
        && linked < unlinked_bytes / 10;
    // An unlinked heading or label can belong to the body without helping pick it.
    let can_keep_for_context = (b.paragraph || supplement || detail)
        && (linked == 0
            || references
            // A numbered roster can link the name and put the jurisdiction after a break.
            || linked_heading && b.paragraph_tag && text.contains(',')
                && text.split_once(": ").is_some_and(|(label, _)| label.ends_with(|c: char| c.is_ascii_digit()))
            || linked_context
            || linked_heading
                && text.contains([':', '：'])
                && text.bytes().filter(u8::is_ascii_digit).count() >= 7);
    // Captions support a selected story but never compete with its prose.
    if b.caption && ((linked > 0 && !references) || (!b.chart_row && len < 40)) {
        return;
    }
    if len == 0 || (!b.paragraph && !supplement && !detail && len < 40) {
        return;
    }
    let hits = text
        .split_whitespace()
        .filter(|w| {
            let word = w.trim_matches(|c: char| c.is_ascii_punctuation());
            if word.is_ascii() && !word.bytes().any(|b| b.is_ascii_uppercase()) {
                words.contains(word)
            } else {
                words.contains(word.to_lowercase().as_str())
            }
        })
        .count();
    let semantic = b.semantic;
    let punctuation = text.contains(SENTENCE_ENDS);
    let weak_prose = hits < 3 && !punctuation && len < 90 && !semantic;
    let context_only = detail
        || b.caption
        || b.pullquote
        || b.image_credit
        || (supplement && !b.paragraph && len < 40)
        || edge_label.is_some()
        || linked_context
        || (len < 12 && !short_sentence)
        || weak_prose;
    if context_only && !can_keep_for_context {
        return;
    }
    let mut score = hits.min(50)
        + len.min(600) / 30
        + usize::from(punctuation) * 3
        + usize::from(semantic) * 5
        + usize::from(b.paragraph) * 2;
    if context_only {
        score = 0;
    }
    // Keep one extra ancestor so we can inspect siblings of the winning group.
    let mut groups: Vec<_> = parents.iter().rev().take(4).map(|p| p.id).collect();
    if !b.paragraph || groups.is_empty() {
        groups.insert(0, b.id)
    }
    let sentence = sentence_end || text.ends_with([':', '”', '’']);
    // Shared page ancestors must not combine the scores of separate articles.
    let scoring_levels = if b.paragraph { 3 } else { 4 };
    let scoring_levels = groups
        .iter()
        .position(|group| Some(*group) == b.article)
        .map_or(scoring_levels, |article| (article + 1).min(scoring_levels));
    passages.push(Passage {
        supporting_list_item,
        chart_row: b.chart_row,
        article: b.article,
        body: b.body,
        paragraph: b.paragraph,
        id: b.id,
        unlinked: linked == 0,
        edge_label,
        text: raw.render(text),
        prose_group: b.prose_group,
        groups,
        scoring_levels,
        score,
        stopword_hits: hits,
        sentence,
    });
}

// Header media need a matching selected excerpt or a matching headline
// and opening paragraph. Slides need selected prose on both sides.
fn photo_position(label: ElementRef, body: &str) -> Option<usize> {
    let empty = HashSet::new();
    if std::iter::once(label)
        .chain(label.ancestors().filter_map(ElementRef::wrap))
        .any(|v| {
            hidden_control(v)
                || access_marker(v)
                || id_or_class(v).any(|c| RESTRICTED.is_match(c))
                || matches!(v.value().name(), "a" | "aside")
                || v != label
                    && !named(v, "f-carousel")
                    && !named(v, "f-carousel__slide")
                    && hidden(v, true, &empty, false, false)
        })
    {
        return None;
    }
    let parent = label.parent().and_then(ElementRef::wrap)?;
    fn elements(e: ElementRef<'_>) -> impl Iterator<Item = ElementRef<'_>> {
        e.descendants().filter_map(ElementRef::wrap)
    }
    let image = |e: ElementRef| elements(e).any(|n| n.value().name() == "img");
    if label.value().name() == "div" && !named(label, "article-image-caption") {
        let media = label.prev_siblings().find_map(ElementRef::wrap)?;
        let photo = media.child_elements().next()?;
        let headline = elements(label.ancestors().filter_map(ElementRef::wrap).last()?)
            .find(|n| n.value().name() == "h1")?;
        let lead = body.lines().next()?;
        return (named(media, "img-detail-desk")
            && photo.value().name() == "img"
            && !hidden_control(media)
            && !hidden_control(photo)
            && !hidden(label, true, &empty, false, false)
            && label.child_elements().next().is_none()
            && photo.attr("alt") == Some(visible_heading(headline, &empty).as_str())
            && lead.len() >= 48
            && label
                .next_siblings()
                .filter_map(ElementRef::wrap)
                .filter(|n| n.value().name() == "div")
                .take(3)
                .find(|n| article_body(*n))
                .and_then(|flow| flow.child_elements().find(|n| n.value().name() == "p"))
                .is_some_and(|p| visible_heading(p, &empty) == lead))
        .then_some(0);
    }
    if label.value().name() == "span" {
        let media = label.prev_siblings().find_map(ElementRef::wrap)?;
        let lead = body.lines().next()?;
        return (lead.len() >= 48
            && image(media)
            && !hidden_control(media)
            && parent
                .next_siblings()
                .filter_map(ElementRef::wrap)
                .take(2)
                .any(|flow| {
                    flow.value()
                        .classes()
                        .any(|c| c.ends_with("_postBodyContainer"))
                        && elements(flow)
                            .find(|p| p.value().name() == "p")
                            .is_some_and(|p| visible_heading(p, &empty) == lead)
                }))
        .then_some(0);
    }
    if label.value().name() == "p" {
        let media = label.prev_siblings().find_map(ElementRef::wrap)?;
        if label
            .value()
            .classes()
            .any(|c| c.ends_with("head_img-info"))
        {
            let header = parent.parent().and_then(ElementRef::wrap)?;
            let lead = body.lines().next()?;
            let caption = visible_heading(label, &empty);
            return (header.value().name() == "header"
                && header
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|v| v.value().name() == "article")
                && lead.len() >= 48
                && !hidden(label, true, &empty, false, false)
                && elements(media).any(|v| {
                    v.value().name() == "img"
                        && v.attr("alt").is_some_and(|alt| normalize(alt) == caption)
                })
                && header
                    .next_siblings()
                    .filter_map(ElementRef::wrap)
                    .take(6)
                    .any(|n| {
                        elements(n)
                            .any(|p| p.value().name() == "p" && visible_heading(p, &empty) == lead)
                    }))
            .then_some(0);
        }
        let title = label
            .next_siblings()
            .filter_map(ElementRef::wrap)
            .take(3)
            .find(|e| e.value().name() == "h1")?;
        let headline = visible_heading(title, &empty);
        let lead = body.lines().next()?;
        return (!headline.is_empty()
            && lead.len() >= 48
            && elements(media)
                .any(|e| e.attr("alt") == Some(&headline) && e.value().name() == "img")
            && title
                .next_siblings()
                .filter_map(ElementRef::wrap)
                .take(5)
                .any(|n| {
                    elements(n)
                        .any(|p| p.value().name() == "p" && visible_heading(p, &empty) == lead)
                }))
        .then_some(0);
    }
    if !image(parent) {
        return None;
    }
    if named(label, "article-image-caption") {
        if !named(parent, "article-featured-image") {
            return None;
        }
        let header = parent
            .prev_siblings()
            .filter_map(ElementRef::wrap)
            .take(3)
            .find(|v| named(*v, "article-header"))?;
        return elements(header)
            .any(|e| named(e, "article-excerpt") && visible_heading(e, &empty) == body)
            .then_some(body.len());
    }
    let group = parent.parent().and_then(ElementRef::wrap)?;
    if !named(group, "f-carousel")
        || !group
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|e| e.value().name() == "article")
    {
        return None;
    }
    std::iter::once(group)
        .chain(group.ancestors().filter_map(ElementRef::wrap))
        .take(3)
        .find_map(|flow| {
            let left = flow.prev_siblings().find_map(ElementRef::wrap)?;
            let right = flow.next_siblings().find_map(ElementRef::wrap)?;
            let a = visible_heading(left, &empty);
            let b = visible_heading(right, &empty);
            let pos = body.find(&b).filter(|pos| body[..*pos].ends_with("\n\n"))?;
            (a.len() >= 48 && b.len() >= 48 && body[..pos].lines().any(|line| line == a))
                .then_some(pos)
        })
}

// Use already selected text to place image captions. A caption alone
// cannot make a card into the main article.
fn sponsored_element(e: ElementRef) -> bool {
    named(e, "sponsored")
        || named(e, "sponsored-content")
        || e.attr("rel").is_some_and(|v| {
            v.split_ascii_whitespace()
                .any(|s| s.eq_ignore_ascii_case("sponsored"))
        })
}

fn unrelated_detail(n: ElementRef) -> bool {
    excluded_photo(n) || noneditorial_detail(n)
}

// A completed stream segment can carry the hidden attribute. Apply
// content exclusions independently of that layout decision.
fn noneditorial_detail(n: ElementRef) -> bool {
    matches!(
        n.value().name(),
        "aside"
            | "nav"
            | "footer"
            | "script"
            | "style"
            | "form"
            | "button"
            | "template"
            | "noscript"
    ) || noneditorial_attributes(n)
}

fn noneditorial_attributes(n: ElementRef) -> bool {
    n.attr("data-ad-slot").is_some()
        || n.attr("inert").is_some()
        || [
            "data-premium",
            "data-is-premium",
            "data-paywall",
            "data-paywall-wrapper",
            "data-paid",
        ]
        .iter()
        .any(|key| {
            n.attr(key)
                .is_some_and(|v| v.trim() != "0" && !v.trim().eq_ignore_ascii_case("false"))
        })
        || id_or_class(n)
            .flat_map(str::split_ascii_whitespace)
            .any(|c| {
                matches!(
                    c,
                    "advertisement"
                        | "ad-container"
                        | "promo"
                        | "subscription-only"
                        | "related"
                        | "ad-slot"
                        | "paywall"
                        | "paid-content"
                        | "subscriber-only"
                        | "premium-content"
                        | "d-none"
                        | "newsletter"
                        | "social-share"
                        | "ad"
                        | "comments"
                )
            })
}

fn excluded_photo(n: ElementRef) -> bool {
    // A decorative gallery image may be excluded from the accessibility
    // tree while the figure and its separate text caption remain visible.
    let decorative = n.value().name() == "img"
        && n.attr("role") == Some("presentation")
        && n.attr("alt") == Some("")
        && n.attr("src").is_some_and(|v| !v.trim().is_empty());
    let hidden = if decorative {
        hidden_layout(n)
    } else {
        hidden_control(n)
    };
    hidden
        || access_marker(n)
        || named(n, "hidden")
        || named(n, "unpublished")
        || named(n, "premium")
        || named(n, "sponsored-post")
        || n.attr("role") == Some("complementary")
        || n.attr("data-sponsored")
            .is_some_and(|v| !matches!(v, "false" | "0"))
        || sponsored_element(n)
}

// Check image ancestry, not neighboring gallery controls. An accessible
// image may coexist with a hidden thumbnail or a hidden download link.
fn excluded_caption(label: ElementRef) -> bool {
    if excluded_photo(label) {
        return true;
    }
    let Some(figure) = label
        .parent()
        .and_then(ElementRef::wrap)
        .filter(|p| p.value().name() == "figure")
    else {
        return false;
    };
    if excluded_photo(figure)
        || figure
            .ancestors()
            .filter_map(ElementRef::wrap)
            .take(4)
            .any(sponsored_element)
    {
        return true;
    }
    let mut found = false;
    for image in figure
        .descendent_elements()
        .take(64)
        .filter(|e| e.value().name() == "img")
    {
        found = true;
        if !excluded_photo(image)
            && !image
                .ancestors()
                .filter_map(ElementRef::wrap)
                .take_while(|p| *p != figure)
                .any(excluded_photo)
        {
            return false;
        }
    }
    found
}

fn anchored_photos(doc: &Html, url: &str, title: &str, body: &mut String) {
    static LABELS: LazyLock<scraper::Selector> = LazyLock::new(|| {
        scraper::Selector::parse("figure > figcaption, .caption > figcaption:first-child, .fr-img-wrap > .fr-inner, figure .ImageCaption").unwrap()
    });
    let noneditorial = |n: ElementRef| {
        excluded_photo(n)
            || matches!(
                n.value().name(),
                "aside" | "nav" | "footer" | "template" | "button" | "noscript"
            )
            || id_or_class(n).any(|c| {
                RESTRICTED.is_match(c)
                    || c.split_ascii_whitespace()
                        .any(|t| t != "disable-ads" && NOISE.is_match(t))
            })
    };
    for label in doc
        .tree
        .nodes()
        .filter_map(ElementRef::wrap)
        .filter(|e| {
            (e.value().name() == "figcaption"
                || e.attr("class")
                    .is_some_and(|c| c.contains("fr-inner") || c.contains("ImageCaption")))
                && e.parent().is_some()
                && LABELS.matches(e)
        })
        .take(24)
    {
        let title_confirmed = named(label, "ImageCaption");
        // Only restore plain labels. Flattening nested markup duplicates
        // existing caption lines or glues photo credits and icon titles to them.
        if label.child_elements().next().is_some() {
            continue;
        }
        let text = normalize(&label.text().collect::<String>());
        if !(20..=650).contains(&text.chars().count())
            || body.contains(&text)
            || signed_credit(&text)
            || noneditorial(label)
            || label
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|n| n.value().name() == "a" || noneditorial(n))
        {
            continue;
        }
        let Some(parent) = label.parent().and_then(ElementRef::wrap) else {
            continue;
        };
        let header = named(parent, "caption") && parent.value().name() == "div";
        let editor = named(label, "fr-inner");
        let media = if header {
            parent
                .parent()
                .and_then(ElementRef::wrap)
                .filter(|e| named(*e, "articleHeader"))
        } else if editor {
            parent
                .parent()
                .and_then(ElementRef::wrap)
                .filter(|e| named(*e, "fr-img-caption"))
        } else {
            label
                .ancestors()
                .filter_map(ElementRef::wrap)
                .take(5)
                .find(|e| e.value().name() == "figure")
        };
        let Some(media) = media else { continue };
        if !media.descendent_elements().any(|e| {
            e.value().name() == "img"
                && !noneditorial(e)
                && !e
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .take_while(|n| *n != media)
                    .any(noneditorial)
                && (!title_confirmed || e.attr("title").is_some_and(|v| v.starts_with(&text)))
        }) {
            continue;
        }
        let anchor = if header {
            next_element(parent).filter(|e| named(*e, "subtitle"))
        } else if editor {
            media
                .parent()
                .and_then(ElementRef::wrap)
                .filter(|p| p.value().name() == "p")
                .and_then(|p| {
                    p.next_siblings()
                        .filter_map(ElementRef::wrap)
                        .take(2)
                        .find(|s| !normalize(&s.text().collect::<String>()).is_empty())
                })
        } else if title_confirmed {
            media
                .next_siblings()
                .filter_map(ElementRef::wrap)
                .take(2)
                .find(|e| e.value().name() != "figure")
        } else {
            next_element(media)
        };
        let Some(anchor) = anchor else {
            if let Some(prose) = anchored_lines::header_report(doc, url, title, body, media, &text)
            {
                // Keep the caption with its lead. This preserves the original
                // paragraphs for consumers that select an opening excerpt.
                body.insert_str(0, &format!("{prose}\n"));
            }
            continue;
        };
        if noneditorial(anchor)
            || !(anchor.value().name() == "p"
                || title_confirmed && named(anchor, "text_editor_paragraph"))
        {
            continue;
        }
        let line = normalize(&anchor.text().collect::<String>());
        if line.chars().nth(44).is_none() || header && !body.starts_with(&line) {
            continue;
        }
        if let Some(pos) = body.find(&line) {
            if (pos == 0 || body[..pos].ends_with("\n\n"))
                && !body[pos + line.len()..].contains(&line)
            {
                body.insert_str(pos, &format!("{text}\n\n"));
            }
        }
    }
}

// A photo label can be outside the prose container. Only attach it to
// a nearby paragraph already selected from the same flow. Never use a
// caption alone to turn an empty result into a successful extraction.
fn editorial_photos(doc: &Html, body: &mut String) {
    let empty = HashSet::new();
    for label in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| {
            e.value().name() == "figcaption"
                && e.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|p| named(p, "f-carousel__slide"))
                || e.value().name() == "span"
                    && e.value()
                        .classes()
                        .any(|c| c.ends_with("_postMainImageCaption"))
                || e.value().name() == "p"
                    && e.value()
                        .classes()
                        .any(|c| c.ends_with("__legenda") || c.ends_with("head_img-info"))
                || named(*e, "img-detail-desk")
                || matches!(e.value().name(), "div" | "td")
                    && e.value().classes().any(|c| {
                        matches!(
                            c,
                            "pCaption"
                                | "article-image-caption"
                                | "caption-img"
                                | "caption-content"
                                | "iminfo"
                                | "art_video_caption"
                        )
                    })
        })
        .take(32)
    {
        let detail = named(label, "img-detail-desk");
        let label = if detail {
            let Some(caption) = next_element(label).filter(|e| e.value().name() == "div") else {
                continue;
            };
            caption
        } else {
            label
        };
        if matches!(label.value().name(), "p" | "span" | "figcaption")
            || detail
            || named(label, "article-image-caption")
        {
            if let Some(pos) = photo_position(label, body) {
                let text = normalize(
                    &label
                        .children()
                        .filter_map(|c| c.value().as_text())
                        .map(|v| &**v)
                        .collect::<String>(),
                );
                if (25..=650).contains(&text.chars().count())
                    && !signed_credit(&text)
                    && !body.contains(&text)
                {
                    if pos == body.len() {
                        body.push_str("\n\n");
                        body.push_str(&text);
                    } else {
                        body.insert_str(pos, &format!("{text}\n\n"));
                    }
                }
            }
            continue;
        }
        let Some(media) = label
            .ancestors()
            .filter_map(ElementRef::wrap)
            .take(6)
            .find(|p| match p.value().name() {
                "table" => named(*p, "picture"),
                "figure" => true,
                "div" => {
                    named(*p, "article-asset-image")
                        || named(*p, "artimgwrp")
                        || p.value().classes().any(|c| c.ends_with("-image-wrap"))
                }
                _ => false,
            })
        else {
            continue;
        };
        if !media
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|n| matches!(n.value().name(), "img" | "video"))
            || std::iter::once(label)
                .chain(label.ancestors().filter_map(ElementRef::wrap))
                .any(|v| {
                    hidden_control(v)
                        || access_marker(v)
                        || v.value().name() == "a"
                        || id_or_class(v).any(|c| RESTRICTED.is_match(c))
                        || !(v == label
                            || named(v, "article-img-caption-wrap")
                            || named(v, "art_video_caption_credit_wrapper"))
                            && hidden(v, true, &empty, false, false)
                })
        {
            continue;
        }
        let Some(node) = label
            .child_elements()
            .find(|v| matches!(v.value().name(), "span" | "p"))
            .or_else(|| named(label, "iminfo").then_some(label))
        else {
            continue;
        };
        if node != label && (hidden(node, true, &empty, false, false) || access_marker(node)) {
            continue;
        }
        let text = visible_heading(node, &empty);
        if !(25..=650).contains(&text.chars().count()) || signed_credit(&text) {
            continue;
        }
        // The ordinary scorer may already have selected a stand-alone
        // caption which the writer repeats at the start of the next line.
        if body.contains(&text) {
            if body
                .strip_prefix(&text)
                .and_then(|rest| rest.strip_prefix("\n\n"))
                .is_some_and(|rest| rest.starts_with(&text))
            {
                body.drain(..text.len() + 2);
            }
            continue;
        }
        let flow = if named(media, "artimgwrp") {
            media.parent().and_then(ElementRef::wrap).unwrap_or(media)
        } else {
            media
        };
        for next in flow.next_siblings().filter_map(ElementRef::wrap).take(5) {
            if !matches!(next.value().name(), "p" | "div")
                || hidden(next, true, &empty, false, false)
            {
                continue;
            }
            let anchor = normalize(&next.text().take(8).collect::<String>());
            let prefix = anchor.chars().take(48).collect::<String>();
            if prefix.chars().count() < 46 {
                continue;
            }
            if let Some(pos) = body
                .find(&prefix)
                .filter(|pos| *pos == 0 || body[..*pos].ends_with("\n\n"))
            {
                body.insert_str(pos, &format!("{text}\n\n"));
                break;
            }
        }
    }
}

// A release can put the actual launch date in a subtitle inside the h1.
fn release_subtitle(e: ElementRef) -> Option<String> {
    let date = if named(e, "news-date") {
        e
    } else {
        e.prev_siblings()
            .find_map(ElementRef::wrap)
            .filter(|v| named(*v, "news-date"))?
    };
    let head = date.prev_siblings().find_map(ElementRef::wrap)?;
    let sub = head.child_elements().last()?;
    if head.value().name() != "h1"
        || !named(sub, "sub-title")
        || sub.value().name() != "span"
        || sub.child_elements().next().is_some()
        || [head, sub].into_iter().any(|e| !public_element(e))
    {
        return None;
    }
    Some(normalize(&sub.text().collect::<String>()))
}

// A lead photo may sit in a separate wrapper immediately before the story.
// Use alt only to corroborate visible prose, allowing a trailing credit.
// A low-scoring, punctuation-free caption may have been discarded before
// selection. Keep it only beside its own selected section or prose.
fn preceding_photo(e: ElementRef) -> Option<String> {
    let f = e.prev_siblings().find_map(ElementRef::wrap)?;
    if f.value().name() != "figure" {
        return None;
    }
    let mut children = f.child_elements();
    let image = children.next()?;
    let caption = children.next()?;
    if caption.value().name() != "figcaption" || children.next().is_some() {
        return None;
    }
    let text = match e.value().name() {
        "h2" if image.value().name() == "img"
            && f.prev_siblings().find_map(ElementRef::wrap).is_none()
            && caption.child_elements().next().is_none() =>
        {
            caption
        }
        "p" if image.value().name() == "a"
            && image
                .descendants()
                .filter_map(ElementRef::wrap)
                .any(|el| el.value().name() == "img")
            && f.prev_siblings()
                .find_map(ElementRef::wrap)
                .is_some_and(|p| p.value().name() == "p") =>
        {
            caption
                .child_elements()
                .next()
                .filter(|c| c.value().name() == "div")?
        }
        _ => return None,
    };
    let empty = HashSet::new();
    if [f, caption, text].iter().any(|v| {
        hidden(*v, true, &empty, false, false) || access_marker(*v) || v.attr("inert").is_some()
    }) || text.child_elements().next().is_some()
    {
        return None;
    }
    let s = normalize(&text.text().collect::<String>());
    (s.chars().nth(39).is_some() && !s.contains(['.', '!', '?'])).then_some(s)
}

fn adjacent_caption(e: ElementRef, text: &str, winner: NodeId) -> bool {
    if text.chars().nth(39).is_some()
        && e.child_elements().any(|c| c.value().name() == "cite")
        && e.parent().and_then(ElementRef::wrap).is_some_and(|r| {
            named(r, "reference")
                && r.prev_siblings()
                    .find_map(ElementRef::wrap)
                    .is_some_and(|img| img.value().name() == "img")
                && r.parent().and_then(ElementRef::wrap).is_some_and(|cover| {
                    named(cover, "article_image") && cover.next_siblings().any(|n| n.id() == winner)
                })
        })
    {
        return true;
    }
    e.value().name() == "p"
        && e.prev_siblings()
            .find_map(ElementRef::wrap)
            .filter(|img| img.value().name() == "img")
            .and_then(|img| img.attr("alt"))
            .map(str::trim)
            .is_some_and(|alt| {
                alt.chars().nth(39).is_some()
                    && text.strip_prefix(alt).is_some_and(|tail| {
                        tail.is_empty() || tail.starts_with(char::is_whitespace)
                    })
            })
        && e.ancestors()
            .filter_map(ElementRef::wrap)
            .take_while(|n| !matches!(n.value().name(), "article" | "main"))
            .any(|n| next_element(n).is_some_and(|next| next.id() == winner))
}

fn review_card(e: ElementRef) -> bool {
    e.attr("data-star").is_some() && e.attr("data-vote").is_some()
}

fn review_label(e: ElementRef) -> bool {
    let mut children = e.child_elements();
    let (Some(first), Some(second)) = (children.next(), children.next()) else {
        return false;
    };
    let label = match (first.value().name(), second.value().name()) {
        ("span", "ul" | "ol") => true,
        // Verdict following the overall meter.
        ("div", "span") => first.child_elements().any(percentage_label),
        // A pair of spans contains a category name and its visible score.
        ("span", "span") => second.text().next().is_some_and(|text| {
            text.trim()
                .strip_suffix('%')
                .is_some_and(|s| s.parse::<u8>().is_ok_and(|n| n <= 100))
        }),
        _ => false,
    };
    label
        && e.ancestors()
            .filter_map(ElementRef::wrap)
            .take(4)
            .any(review_card)
}

// Read editorial markup within the winning column and its enclosing
// container. A nested article or body is a separate source of prose.
fn marked_supplement(
    e: ElementRef<'_>,
    winner: NodeId,
    parent: Option<NodeId>,
    before: bool,
    passage: &Passage,
) -> bool {
    let prose = passage.stopword_hits > 2;
    let mut marked = false;
    let mut media_summary = false;
    let separate_credit = named(e, "credit");
    // A gallery may label each linked photo with just a few words.
    // Non-figure ARIA rows require the separate dated-table check.
    let mut figure_detail = passage.chart_row
        && e.ancestors()
            .filter_map(ElementRef::wrap)
            .any(|a| a.value().name() == "figure")
        || e.value().name() == "p"
            && e.child_elements()
                .any(|c| named(c, "gallery-caption") && image_caption(c));
    if e.value().name() == "div"
        && e.child_elements()
            .filter(|c| c.value().name() == "br")
            .take(2)
            .count()
            == 2
        && e.prev_siblings()
            .find_map(ElementRef::wrap)
            .is_some_and(|h| named(h, "infobox-title"))
        && !e
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|c| c.value().name() == "a")
    {
        figure_detail = true;
    }
    for node in std::iter::once(e).chain(e.ancestors().filter_map(ElementRef::wrap)) {
        if node.id() == winner || Some(node.id()) == parent {
            return marked || (node.id() == winner && figure_detail);
        }
        if matches!(node.value().name(), "article" | "main")
            || article_body(node)
            || gallery_item(node)
        {
            return false;
        }
        // Rich-text editors can wrap a table in more presentation layers
        // than the scoring window reaches. Only restore cells in the winner.
        if node.value().name() == "table"
            && node.attr("data-hook") == Some("table-component")
            && node.attr("role") != Some("presentation")
            && passage.unlinked
            && e.attr("data-ricos-paragraph").is_some()
        {
            figure_detail = true;
        }
        if e.value().name() == "p" && node.value().name() == "figure" {
            // A quote and its attribution, or an image and its description,
            // can be nested more deeply than the surrounding paragraphs.
            let wrapper = e.parent().and_then(ElementRef::wrap);
            // Table source notes often follow a scrollable table wrapper.
            marked |= prose
                && wrapper == Some(node)
                && e.prev_siblings()
                    .find_map(ElementRef::wrap)
                    .is_some_and(|prev| {
                        prev.descendants()
                            .filter_map(ElementRef::wrap)
                            .any(|n| n.value().name() == "table")
                    });
            figure_detail |= wrapper.is_some_and(|w| {
                w.value().name() == "blockquote" && w.parent().is_some_and(|p| p.id() == node.id())
                    || w.attr("id").is_some_and(|id| {
                        node.descendants().filter_map(ElementRef::wrap).any(|v| {
                            v.value().name() == "img" && v.attr("aria-describedby") == Some(id)
                        })
                    })
            });
        }
        if review_card(node) {
            // The heading often carries the regular price, while the
            // summary quotes a discount with conditions listed below.
            figure_detail |= percentage_label(e)
                || (heading_tag(e.value().name()) && e.parent() == Some(*node))
                || (passage.unlinked
                    && (e.value().name() == "li" || e.value().name() == "div" && review_label(e)))
                || (prose
                    && e.value().name() == "p"
                    && e.ancestors()
                        .filter_map(ElementRef::wrap)
                        .take_while(|a| *a != node)
                        .any(|a| named(a, "ratings-summary")));
        }
        marked |= (e.value().name() == "p"
            && node.attr("class").is_some_and(|c| c.contains("toolBox"))
            && named(node, "redakce")
            && node
                .child_elements()
                .next()
                .is_some_and(|h| heading_tag(h.value().name())))
            || (node.value().name() == "figcaption" || image_caption(node))
            || (before && (deck(node) || photo_credit(node)))
            || (!separate_credit && named(node, "captionText"))
            || (prose && media_summary && has_itemprop(node, "associatedMedia"));
        media_summary |= named(node, "summary");
    }
    false
}

fn signed_credit(text: &str) -> bool {
    let credit = text
        .strip_prefix("-- ")
        .or_else(|| text.strip_prefix("— "))
        .unwrap_or_default();
    ["by ", "compiled by ", "edited by ", "reporting by "]
        .iter()
        .any(|prefix| {
            credit
                .strip_prefix(prefix)
                .is_some_and(|name| !name.is_empty())
        })
}

fn heading_tag(tag: &str) -> bool {
    matches!(tag, "h2" | "h3" | "h4" | "h5" | "h6")
}

// The last visible passage before a selected column may label that column.
fn column_label(e: ElementRef, first: ElementRef, text: &str) -> bool {
    match e.value().name() {
        "div" => {
            e.value().classes().any(|c| c.ends_with("__subttl"))
                && e.prev_siblings()
                    .find_map(ElementRef::wrap)
                    .is_some_and(|h| h.value().name() == "h1")
        }
        "h2" => e.parent().and_then(ElementRef::wrap).is_some_and(|title| {
            named(title, "cell-title")
                && next_element(title).is_some_and(|body| {
                    named(body, "cell-description")
                        && first.parent().is_some_and(|p| p.id() == body.id())
                })
        }),
        "p" => {
            // The public preview can end mid-sentence after a full sentence.
            let preview = text.chars().nth(89).is_some() && text.contains(['।', '.', '!', '?']);
            let dateline = text.split_once('|').is_some_and(|(byline, place)| {
                !byline.trim().is_empty() && !place.trim().is_empty() && !place.contains('|')
            });
            (dateline || preview)
                && next_element(e).is_some_and(|body| {
                    named(body, "paywallBlockedContent")
                        && first.parent().is_some_and(|p| p.id() == body.id())
                })
        }
        _ => false,
    }
}

fn opening_heading(e: ElementRef) -> bool {
    let inline_only = e
        .descendants()
        .skip(1)
        .filter_map(ElementRef::wrap)
        .all(|child| {
            matches!(
                child.value().name(),
                "strong" | "b" | "em" | "i" | "span" | "br"
            )
        });
    inline_only
        && (heading_tag(e.value().name())
            || e.value().name() == "p"
                && e.children().all(|child| match child.value() {
                    Node::Text(text) => {
                        let text = text.trim();
                        text.is_empty()
                            || (text.starts_with('(')
                                && text.ends_with(')')
                                && e.child_elements()
                                    .any(|c| matches!(c.value().name(), "b" | "strong")))
                    }
                    Node::Element(element) => {
                        matches!(element.name(), "strong" | "b" | "em" | "br")
                    }
                    _ => true,
                }))
}

// A ticketing sentence may link the entire predicate. Require an event
// year and a visible domain corroborated by the destination of the link.
fn dated_source(e: ElementRef, text: &str) -> bool {
    let Some(domain) = text
        .strip_suffix('.')
        .and_then(|s| s.split_whitespace().next_back())
    else {
        return false;
    };
    if !domain.contains('.')
        || !text
            .split_whitespace()
            .any(|w| w.len() == 4 && w.parse::<u16>().is_ok_and(|v| (1900..=2100).contains(&v)))
    {
        return false;
    }
    e.child_elements().any(|a| {
        a.value().name() == "a"
            && a.attr("href")
                .and_then(|href| href.strip_prefix("https://"))
                .is_some_and(|host| {
                    let host = host.trim_end_matches('/');
                    host.strip_prefix("www.")
                        .unwrap_or(host)
                        .eq_ignore_ascii_case(domain)
                })
    })
}

fn next_element(e: ElementRef) -> Option<ElementRef> {
    e.next_siblings().filter_map(ElementRef::wrap).next()
}

fn headline_kicker(heading: ElementRef, article: ElementRef) -> bool {
    if !heading_tag(heading.value().name()) || !opening_heading(heading) {
        return false;
    }
    let Some(parent) = heading.parent().and_then(ElementRef::wrap) else {
        return false;
    };
    let label = if parent == article {
        heading
    } else if parent.value().name() == "div"
        && parent
            .parent()
            .is_some_and(|node| node.id() == article.id())
        && parent.child_elements().count() == 1
        && normalize(&parent.text().collect::<String>())
            == normalize(&heading.text().collect::<String>())
    {
        parent
    } else {
        return false;
    };
    next_element(label).is_some_and(|e| e.value().name() == "h1")
}

// A page may append a full second story or a disclosure below the main
// story. Associate a matching visible headline with its containing article,
// or the one article next to its header. Avoid guesses across page regions.
fn headline_article(heading: ElementRef<'_>) -> Option<(NodeId, ElementRef<'_>)> {
    for region in heading.ancestors().take(8).filter_map(ElementRef::wrap) {
        match region.value().name() {
            "article" => return Some((region.id(), region)),
            "main" | "body" | "nav" | "aside" | "a" => break,
            _ => {
                let mut articles = region
                    .child_elements()
                    .filter(|e| e.value().name() == "article");
                if let Some(first) = articles.next() {
                    return articles.next().is_none().then_some((first.id(), region));
                }
            }
        }
    }
    None
}

// Infinite scroll can repeat the entire story template without <article>.
// Only isolate a repeated panel when both page titles identify its heading
// and it contains independent prose. Ordinary section headings are not slides.
fn repeated_story(
    headings: &[ElementRef],
    title: &str,
    og: Option<&str>,
    segments: &HashSet<&str>,
) -> Option<NodeId> {
    if !(2..=64).contains(&headings.len()) {
        return None;
    }
    let name = title.split(" | ").next()?;
    if name.chars().nth(11).is_none() || og?.split(" | ").next()? != name {
        return None;
    }
    let mut matches = headings
        .iter()
        .filter(|h| visible_heading(**h, segments) == name);
    let selected = matches.next()?;
    let panel = selected.parent().and_then(ElementRef::wrap)?;
    let class = panel.attr("class").filter(|s| !s.trim().is_empty())?;
    if matches.next().is_some() || !matches!(panel.value().name(), "div" | "section") {
        return None;
    }
    // A lead story can use a different layout from the following stories.
    // Keep the unique metadata match only when each heading owns a separate
    // prose panel. The caller also verifies two scored paragraphs in the lead.
    if headings.len() >= 3
        && *selected == headings[0]
        && selected.value().name() == "h1"
        && headings.iter().skip(1).all(|h| {
            h.parent().and_then(ElementRef::wrap).is_some_and(|other| {
                other != panel
                    && other.value().name() == panel.value().name()
                    && !other.ancestors().any(|n| n.id() == panel.id())
                    && !panel.ancestors().any(|n| n.id() == other.id())
                    && other
                        .descendants()
                        .filter_map(ElementRef::wrap)
                        .filter(|e| e.value().name() == "p")
                        .nth(1)
                        .is_some()
            })
        })
    {
        return Some(panel.id());
    }
    headings
        .iter()
        .any(|h| {
            h.value().name() == selected.value().name()
                && h.parent().and_then(ElementRef::wrap).is_some_and(|peer| {
                    peer != panel
                        && peer.value().name() == panel.value().name()
                        && peer.attr("class") == Some(class)
                })
        })
        .then_some(panel.id())
}

fn responsive_variants(a: ElementRef<'_>, b: ElementRef<'_>) -> bool {
    if a.parent() != b.parent() || a.value().name() != "p" || b.value().name() != "p" {
        return false;
    }
    let complementary = |desktop: ElementRef<'_>, mobile: ElementRef<'_>| {
        desktop.value().classes().any(|s| s == "hidden")
            && desktop
                .value()
                .classes()
                .find_map(|s| s.strip_suffix(":block"))
                .is_some_and(|bp| {
                    mobile
                        .value()
                        .classes()
                        .any(|s| s.strip_suffix(":hidden") == Some(bp))
                })
    };
    complementary(a, b) || complementary(b, a)
}

// A finance app pitch can be ordinary paragraphs between the conclusion
// and a risk disclosure. Require the paired signals, preserving the credit,
// disclosure, and any following reporting.
fn remove_app_pitch(text: &mut String) {
    if !text.contains("mengandung risiko") {
        return;
    }
    let mut lines: Vec<_> = text.split("\n\n").collect();
    let mut tail = lines.iter().enumerate().rev().take(14);
    if !tail.any(|(_, line)| line.contains("mengandung risiko")) {
        return;
    }
    let Some((i, label)) = tail.find(|(_, line)| {
        line.starts_with("Investasi di Aplikasi ") || line.starts_with("Pantau Berita ")
    }) else {
        return;
    };
    if i == 0 || label.len() >= 100 {
        return;
    }
    if label.starts_with("Pantau Berita ") && label.contains(" di Aplikasi ") {
        lines.remove(i);
    } else if label.starts_with("Investasi di Aplikasi ")
        && lines
            .get(i + 1)
            .is_some_and(|line| line.contains(" pioneer aplikasi investasi "))
    {
        let button = lines.get(i + 2).is_some_and(|p| {
            p.len() < 90
                && p.contains(" di ")
                && (p.starts_with("Beli ")
                    || p.starts_with("Pantau ")
                    || p.starts_with("Investasi "))
        });
        lines.drain(i..i + 2 + usize::from(button));
    } else {
        return;
    }
    *text = lines.join("\n\n");
}

// A heading can be followed by a statement of figures rendered as a grid
// of short label/value pairs. Only read plain text, never linked cards.
fn metric_grid(h: ElementRef) -> Option<String> {
    let wrapper = next_element(h)?;
    let grid = wrapper.child_elements().next()?;
    if !named(grid, "grid") {
        return None;
    }
    let empty = HashSet::new();
    let visible = |e| !hidden(e, true, &empty, false, false);
    if !visible(wrapper) || !visible(grid) {
        return None;
    }
    let mut rows = Vec::new();
    for row in grid.child_elements().filter(|e| visible(*e)) {
        let mut cells = row.child_elements();
        let Some((label, value)) = cells.next().zip(cells.next()) else {
            continue;
        };
        if named(value, "tabular-nums")
            && [label, value]
                .into_iter()
                .all(|e| visible(e) && e.child_elements().next().is_none())
        {
            let key = normalize(&label.text().collect::<String>());
            let number = normalize(&value.text().collect::<String>());
            if !key.is_empty() && number.bytes().any(|b| b.is_ascii_digit()) {
                rows.push(format!("{key}: {number}"));
            }
        }
    }
    (rows.len() >= 2).then(|| rows.join("\n\n"))
}

// Inline fact boxes can opt out of automatic ad placement. Treat that
// marker as editorial only for a labelled grid of plain numeric cards.
fn inline_fact_cards(p: ElementRef) -> Option<String> {
    let style = next_element(p)?;
    if style.value().name() != "style" {
        return None;
    }
    let grid = next_element(style)?;
    let prefix = grid
        .value()
        .classes()
        .find_map(|c| c.strip_suffix("-grid"))?;
    if grid.value().name() != "div"
        || !named(grid, "google-auto-ads-ignore")
        || grid.value().classes().count() != 2
        || grid.attr("aria-label")?.trim().is_empty()
        || grid.attr("id").is_some()
        || grid.attr("role").is_some()
        || hidden_control(grid)
        || NOISE.is_match(prefix)
        || access_marker(grid)
    {
        return None;
    }
    let empty = HashSet::new();
    let card = format!("{prefix}-card");
    let mut facts = Vec::new();
    for row in grid.child_elements() {
        if !named(row, &card)
            || row.child_elements().nth(1).is_none()
            || row.descendent_elements().any(|e| {
                !matches!(e.value().name(), "span" | "div")
                    || hidden_control(e)
                    || hidden(e, true, &empty, false, false)
                    || access_marker(e)
            })
        {
            return None;
        }
        let text = normalize(&row.text().collect::<Vec<_>>().join(" "));
        if !text.bytes().any(|b| b.is_ascii_digit()) {
            return None;
        }
        facts.push(text);
    }
    (facts.len() >= 2).then(|| facts.join("\n\n"))
}

// A catalog can place public bibliographic fields just before the usage
// notice. Read only plain label/value rows, never links or SVG content.
fn catalog_details(p: ElementRef) -> Option<String> {
    let card = p.prev_siblings().find_map(ElementRef::wrap)?;
    if !named(card, "bg-card")
        || !p
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|a| a.value().name() == "main")
    {
        return None;
    }
    if !public_element(card) {
        return None;
    }
    let mut fields = Vec::new();
    let (mut pages, mut year) = (false, false);
    for row in card.child_elements() {
        let mut cells = row.child_elements();
        let (label, value) = (cells.next()?, cells.next()?);
        let mut icons = label.child_elements();
        let icon = icons.next()?;
        if !named(row, "justify-between")
            || !public_element(row)
            || cells.next().is_some()
            || icons.next().is_some()
            || icon.value().name() != "svg"
            || ![label, value]
                .into_iter()
                .all(|e| e.value().name() == "span" && public_element(e))
        {
            return None;
        }
        if value.child_elements().next().is_some() {
            continue;
        }
        let key = normalize(
            &label
                .children()
                .filter_map(|n| n.value().as_text().map(|s| &**s))
                .collect::<String>(),
        );
        let text = normalize(&value.text().collect::<String>());
        if key.is_empty() || text.is_empty() {
            return None;
        }
        pages |= named(icon, "lucide-book-open") && text.bytes().any(|b| b.is_ascii_digit());
        year |= named(icon, "lucide-calendar")
            && text.len() == 4
            && text.bytes().all(|b| b.is_ascii_digit());
        fields.push(format!("{key} {text}"));
    }
    (pages && year && fields.len() >= 3).then(|| fields.join("\n\n"))
}

// Short editorial insets often fall outside the scoring depth. Only restore
// them at an existing break between two corroborated story paragraphs.
fn editorial_insets(doc: &Html, text: &mut String) {
    let empty = HashSet::new();
    let node_text = |e: ElementRef| visible_heading(e, &empty);
    let unsafe_node = |e| !public_element(e);
    let anchor = |e: ElementRef| {
        let p = if e.value().name() == "p" {
            e
        } else {
            e.child_elements().find(|v| v.value().name() == "p")?
        };
        let line = node_text(p);
        (line.len() >= 35).then_some(line)
    };
    let candidates = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter_map(|e| match e.value().name() {
            "aside" if e.attr("data-print") == Some("inline-media") => {
                let mut parts = e.child_elements();
                let label = parts.next()?;
                let list = parts.next()?;
                if label.value().name() != "h2"
                    || node_text(label).trim_end_matches(':') != e.attr("title")?
                    || list.value().name() != "ul"
                    || parts.next().is_some()
                {
                    return None;
                }
                let mut lines = vec![node_text(label)];
                for item in list.child_elements() {
                    let line = node_text(item);
                    if item.value().name() != "li" || !line.bytes().any(|b| b.is_ascii_digit()) {
                        return None;
                    }
                    lines.push(line);
                }
                (lines.len() >= 4).then_some((e, e, lines))
            }
            "blockquote" => {
                let cite = e
                    .child_elements()
                    .next()
                    .filter(|v| v.value().name() == "cite")?;
                let author = next_element(cite).filter(|v| v.value().name() == "footer")?;
                let outer = e
                    .ancestors()
                    .take(4)
                    .filter_map(ElementRef::wrap)
                    .find(|v| v.attr("data-embed-button") == Some("paragraphs"))?;
                Some((outer, outer, vec![node_text(cite), node_text(author)]))
            }
            "button" if e.attr("aria-expanded") == Some("true") => {
                let heading = e
                    .parent()
                    .and_then(ElementRef::wrap)
                    .filter(|v| v.value().name() == "h2")?;
                let panel = next_element(heading).filter(|v| {
                    v.attr("id") == e.attr("aria-controls") && v.attr("id").is_some()
                })?;
                let module = panel
                    .child_elements()
                    .next()
                    .filter(|v| v.attr("data-testid") == Some("text-module"))?;
                let mut lines = vec![node_text(e)];
                for p in module
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .filter(|v| v.value().name() == "p")
                {
                    let line = text_with_breaks(p);
                    lines.extend(line.lines().map(normalize).filter(|s| !s.is_empty()));
                }
                if hidden_control(e) || unsafe_node(heading) {
                    return None;
                }
                Some((heading.parent().and_then(ElementRef::wrap)?, panel, lines))
            }
            _ => None,
        });
    for (outer, panel, lines) in candidates.take(24) {
        if lines.len() < 2
            || lines.iter().any(|s| s.is_empty() || text.contains(s))
            || panel
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(unsafe_node)
            || panel
                .descendent_elements()
                .any(|v| unsafe_node(v) || matches!(v.value().name(), "a" | "form"))
        {
            continue;
        }
        let before = outer
            .prev_siblings()
            .filter_map(ElementRef::wrap)
            .take(2)
            .find_map(anchor);
        let after = outer
            .next_siblings()
            .filter_map(ElementRef::wrap)
            .take(2)
            .find_map(anchor);
        if let (Some(before), Some(after)) = (before, after) {
            if let Some(at) = text.find(&format!("{before}\n\n{after}")) {
                text.insert_str(at + before.len(), &format!("\n\n{}", lines.join("\n\n")));
            }
        }
    }
}

// Syndicated quotes can wrap the marked body paragraph or sit inside it.
// Only follow plain layout containers back to the selected story.
fn editorial_quote(e: ElementRef, story: NodeId) -> bool {
    let (mut quote, mut prose) = (false, false);
    for a in e.ancestors().filter_map(ElementRef::wrap) {
        if a.id() == story {
            return quote && prose;
        }
        match a.value().name() {
            "blockquote" if a.attr("class").is_none() => quote = true,
            "div" if a.attr("data-testid") == Some("body-paragraph") => prose = true,
            "div" if named(a, "free-body") => (),
            _ => return false,
        }
    }
    false
}

fn is_status(q: ElementRef) -> bool {
    q.value().name() == "blockquote"
        && named(q, "twitter-tweet")
        && q.child_elements()
            .any(|a| a.attr("href").is_some_and(|h| h.contains("/status/")))
}

fn embedded_status(e: ElementRef, id: NodeId) -> bool {
    let quote = if e.value().name() == "p" {
        e.parent().and_then(ElementRef::wrap)
    } else {
        Some(e)
    };
    quote.is_some_and(|q| {
        if q.value().name() == "div"
            && e.value().name() == "p"
            && q.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|b| b.value().name() == "blockquote" && named(b, "twitter-tweet"))
        {
            let mut children = q.child_elements();
            return children.next().is_some_and(|p| p.value().name() == "p")
                && children.next().is_some_and(|p| {
                    p.value().name() == "p"
                        && !hidden_control(p)
                        && p.child_elements().any(|a| {
                            a.value().name() == "a"
                                && !hidden_control(a)
                                && a.attr("href").is_some_and(|h| {
                                    (h.starts_with("https://x.com/")
                                        || h.starts_with("https://twitter.com/"))
                                        && h.contains("/status/")
                                })
                        })
                })
                && children.next().is_none()
                && q.ancestors().any(|a| a.id() == id);
        }
        is_status(q) && q.ancestors().any(|a| a.id() == id)
    })
}

// A leading image may be outside the winning column. Require its alt
// text to corroborate the visible caption inside the same article.
fn header_photo(e: ElementRef, text: &str) -> bool {
    if next_element(e).is_some_and(|p| named(p, "p1-intro"))
        && e.prev_siblings()
            .find_map(ElementRef::wrap)
            .is_some_and(|wrapper| {
                wrapper
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .take(16)
                    .any(|img| {
                        img.value().name() == "img"
                            && img
                                .attr("alt")
                                .is_some_and(|alt| alt.len() >= 40 && text.starts_with(alt))
                    })
            })
    {
        return true;
    }
    e.parent()
        .and_then(ElementRef::wrap)
        .is_some_and(|h| h.value().name() == "header")
        && e.child_elements().any(|f| {
            f.value().name() == "figure"
                && f.child_elements().any(|c| c.value().name() == "figcaption")
                && f.descendants().filter_map(ElementRef::wrap).any(|img| {
                    img.value().name() == "img"
                        && img
                            .attr("alt")
                            .is_some_and(|alt| alt.len() >= 40 && text.starts_with(alt))
                })
        })
}

// CSS bar charts put their visible values next to empty, percentage-width bars.
// A legend and a trailing source paragraph bracket the repeated rows.
fn css_bar_rows(mut row: ElementRef) -> Option<String> {
    let empty = HashSet::new();
    let public = |e| !hidden(e, true, &empty, false, false) && !access_marker(e);
    let mut rows = Vec::new();
    while row.value().name() == "div" {
        let mut parts = row.child_elements();
        let label = parts.next()?;
        let bar = parts.next()?;
        let style = bar.attr("style")?;
        if parts.next().is_some()
            || !style.contains("width:")
            || !style.contains('%')
            || !style.contains("height:")
            || !public(row)
            || !public(label)
            || !public(bar)
        {
            return None;
        }
        let mut cells = label.child_elements();
        let date = cells.next()?;
        let value = cells.next()?;
        if cells.next().is_some()
            || date.value().name() != "span"
            || value.value().name() != "strong"
            || date.child_elements().next().is_some()
            || value.child_elements().next().is_some()
            || !public(date)
            || !public(value)
        {
            return None;
        }
        let date = visible_heading(date, &empty);
        let value = visible_heading(value, &empty);
        if date.is_empty()
            || !value
                .replace(',', ".")
                .parse::<f64>()
                .is_ok_and(f64::is_finite)
        {
            return None;
        }
        rows.push(format!("{date} {value}"));
        row = next_element(row)?;
    }
    (rows.len() >= 2 && row.value().name() == "p" && public(row)).then(|| rows.join("\n\n"))
}

// A terminal editor table may contain nothing but short unscored values.
// Require an attached editor caption and no linked or restricted cells.
fn closing_data_table(table: ElementRef) -> Option<String> {
    if table.value().name() != "table" || table.attr("role") == Some("presentation") {
        return None;
    }
    let note = next_element(table)?;
    let caption = note.child_elements().next()?;
    if !named(caption, "ckeCaption") {
        return None;
    }
    let empty = HashSet::new();
    if [table, note]
        .into_iter()
        .flat_map(|e| e.descendent_elements())
        .any(|e| {
            e.value().name() == "a" || hidden(e, true, &empty, false, false) || access_marker(e)
        })
    {
        return None;
    }
    let mut lines = Vec::new();
    for row in table
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "tr")
    {
        let cells: Vec<_> = row
            .child_elements()
            .filter(|e| matches!(e.value().name(), "td" | "th"))
            .map(|e| normalize(&e.text().collect::<Vec<_>>().join(" ")))
            .collect();
        lines.push(cells.join(" "));
    }
    if lines
        .iter()
        .filter(|s| s.bytes().any(|b| b.is_ascii_digit()))
        .count()
        < 2
    {
        return None;
    }
    lines.push(visible_heading(caption, &empty));
    Some(lines.join("\n\n"))
}

// Bind inline numerical displays to selected prose. SVG series use
// separate groups for values and periods, not one text node per bar.
// A static report in a body field can contain many interleaved tables,
// charts, and risk notices. Preserve their reading order as a unit only
// when the winning prose belongs to that field and every panel is public.
fn illustrated_report(start: ElementRef) -> Option<String> {
    let field = start
        .ancestors()
        .take(4)
        .filter_map(ElementRef::wrap)
        .find(|e| named(*e, "field-item"))?;
    if !field
        .ancestors()
        .take(2)
        .filter_map(ElementRef::wrap)
        .any(|e| named(e, "field-name-body"))
    {
        return None;
    }
    let mut children = field.child_elements();
    let (summary, report) = (children.next()?, children.next()?);
    if children.next().is_some()
        || summary.value().name() != "p"
        || report.value().name() != "div"
        || !report
            .child_elements()
            .next()?
            .child_elements()
            .any(|e| e.value().name() == "h1")
        || report
            .child_elements()
            .filter(|e| e.value().name() == "h2")
            .nth(1)
            .is_none()
        || report
            .child_elements()
            .filter(|e| e.attr("style").is_some_and(|s| s.contains("flex")))
            .nth(1)
            .is_none()
    {
        return None;
    }
    let empty = HashSet::new();
    let mut tables = 0;
    for e in field.descendants().filter_map(ElementRef::wrap) {
        if !matches!(
            e.value().name(),
            "div"
                | "span"
                | "br"
                | "strong"
                | "p"
                | "h1"
                | "h2"
                | "table"
                | "tr"
                | "td"
                | "th"
                | "tbody"
        ) || hidden(e, true, &empty, false, false)
            || hidden_control(e)
            || access_marker(e)
        {
            return None;
        }
        if e.value().name() == "table" {
            tables += 1;
        }
    }
    (tables >= 2).then(|| {
        std::iter::once(summary)
            .chain(report.child_elements())
            .map(|panel| normalize(&panel.text().collect::<Vec<_>>().join(" ")))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    })
}

// Numeric inserts are adjacent to selected editorial blocks. Do not let
// their short rows, labels or links compete in the prose scoring pass.
fn price_rows(heading: ElementRef) -> Option<String> {
    let row = next_element(heading)?;
    if !row.attr("style")?.contains("space-between") {
        return None;
    }
    let parent = heading.parent().and_then(ElementRef::wrap)?;
    if parent.child_elements().next()? != heading
        || !parent
            .parent()
            .and_then(ElementRef::wrap)?
            .attr("style")?
            .contains("grid")
    {
        return None;
    }
    let empty = HashSet::new();
    let mut values = Vec::new();
    for item in parent
        .child_elements()
        .skip(1)
        .take_while(|e| e.value().name() == "div")
    {
        let mut cells = item.child_elements();
        let (k, v) = (cells.next()?, cells.next()?);
        if cells.next().is_some()
            || k.value().name() != "span"
            || v.value().name() != "strong"
            || !item.attr("style")?.contains("space-between")
        {
            return None;
        }
        if [item, k, v].into_iter().any(|e| !public_element(e))
            || [k, v]
                .into_iter()
                .any(|e| e.child_elements().next().is_some())
        {
            continue;
        }
        let value = visible_heading(v, &empty);
        if value.bytes().any(|b| b.is_ascii_digit()) {
            values.push(format!("{} {value}", visible_heading(k, &empty)))
        }
    }
    (values.len() >= 2).then(|| values.join("\n\n"))
}

fn quote_tiles(heading: ElementRef) -> Option<String> {
    let update = next_element(heading)?;
    if update.value().name() != "div" {
        return None;
    }
    let first = next_element(update)?;
    if !named(first, "tile") {
        return None;
    }
    let second = next_element(first)?;
    if !named(second, "tile") || next_element(second)?.value().name() != "h2" {
        return None;
    }
    let empty = HashSet::new();
    if !public_element(update)
        || update
            .descendants()
            .skip(1)
            .filter_map(ElementRef::wrap)
            .any(|e| !matches!(e.value().name(), "span" | "br") || !public_element(e))
    {
        return None;
    }
    let stamp = visible_heading(update, &empty);
    if !stamp.contains(':') || stamp.bytes().filter(u8::is_ascii_digit).count() < 8 {
        return None;
    }
    let mut out = vec![stamp];
    for tile in [first, second] {
        let mut cols = tile.child_elements();
        let (left, right) = (cols.next()?, cols.next()?);
        let name = left.child_elements().next()?;
        let detail = right.child_elements().next()?;
        let mut fields = detail.child_elements();
        let (key, value) = (fields.next()?, fields.next()?);
        if !named(name, "title")
            || !named(key, "topic")
            || !named(value, "value")
            || [tile, left, right, name, detail, key, value]
                .into_iter()
                .any(|e| !public_element(e))
            || [name, key, value]
                .into_iter()
                .any(|e| e.child_elements().next().is_some())
        {
            return None;
        }
        let number = visible_heading(value, &empty);
        if !number.bytes().any(|b| b.is_ascii_digit()) {
            return None;
        }
        out.push(format!(
            "{} {} {number}",
            visible_heading(name, &empty),
            visible_heading(key, &empty)
        ));
    }
    Some(out.join("\n\n"))
}

fn numbered_plot(panel: ElementRef) -> Option<String> {
    if !panel.attr("style")?.contains("border:") {
        return None;
    }
    let mut children = panel.child_elements();
    let (title, data) = (children.next()?, children.next()?);
    if title.value().name() != "div"
        || data.value().name() != "div"
        || title.child_elements().next().is_some()
    {
        return None;
    }
    let empty = HashSet::new();
    if [panel, title, data].into_iter().any(|e| !public_element(e)) {
        return None;
    }
    let mut lines = vec![visible_heading(title, &empty)];
    for row in data.child_elements() {
        if row.value().name() != "div"
            || !row.attr("style")?.contains("flex")
            || row.descendants().filter_map(ElementRef::wrap).any(|e| {
                !matches!(e.value().name(), "div" | "p" | "span" | "br") || !public_element(e)
            })
        {
            return None;
        }
        let text = normalize(&row.text().collect::<Vec<_>>().join(" "));
        if !text.bytes().any(|b| b.is_ascii_digit()) {
            return None;
        }
        lines.push(text);
    }
    (lines.len() >= 3).then(|| lines.join("\n\n"))
}

fn numeric_image_caption(panel: ElementRef) -> Option<String> {
    if !named(panel, "wp-block-image") || !panel.child_elements().any(|e| e.value().name() == "img")
    {
        return None;
    }
    let caption = panel
        .child_elements()
        .find(|e| e.value().name() == "figcaption")?;
    let mut children = caption.child_elements();
    let source = children.next()?;
    if source.value().name() != "a"
        || children.next().is_some()
        || source.child_elements().next().is_some()
    {
        return None;
    }
    let empty = HashSet::new();
    if [panel, caption, source]
        .into_iter()
        .any(|e| !public_element(e))
    {
        return None;
    }
    let description = caption.children().next()?.value().as_text()?.trim();
    (description.chars().nth(100).is_some()
        && description.ends_with(':')
        && description.bytes().filter(u8::is_ascii_digit).count() >= 8)
        .then(|| visible_heading(caption, &empty))
}

// Canvas plots can expose a static, labelled summary next to the image.
// Bind it to its selected heading, not to a neighbouring chart or ad.
fn canvas_summary(title: ElementRef, label: &str) -> Option<(NodeId, String)> {
    let plot = next_element(title)?;
    let canvas = plot.child_elements().next()?;
    if canvas.value().name() != "canvas" || canvas.attr("aria-label")? != label {
        return None;
    }
    let panel = next_element(plot)?;
    if !named(panel, "stats-container") {
        return None;
    }
    let empty = HashSet::new();
    if panel.descendants().filter_map(ElementRef::wrap).any(|e| {
        hidden(e, true, &empty, false, false)
            || access_marker(e)
            || !matches!(e.value().name(), "div" | "span")
    }) {
        return None;
    }
    let mut rows = Vec::new();
    for row in panel.child_elements() {
        let mut cells = row.child_elements();
        let key = visible_heading(cells.next()?, &empty);
        let value = visible_heading(cells.next()?, &empty);
        if cells.next().is_some() || key.is_empty() || !value.bytes().any(|b| b.is_ascii_digit()) {
            return None;
        }
        rows.push(format!("{key} {value}"));
    }
    (rows.len() >= 2).then(|| (panel.id(), rows.join(" ")))
}

fn inline_chart_data(panel: ElementRef) -> Option<String> {
    let svg = panel.value().name() == "svg";
    if !(svg || panel.value().name() == "div" && named(panel, "spec-list")) {
        return None;
    }
    let empty = HashSet::new();
    let visible = |e| !hidden_except_svg(e, true, &empty, false, false, None) && !access_marker(e);
    if !visible(panel) || !next_element(panel).is_some_and(|p| p.value().name() == "p") {
        return None;
    }
    let mut rows = Vec::new();
    if svg {
        if !panel
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|e| matches!(e.value().name(), "polyline" | "rect" | "path") && visible(e))
        {
            return None;
        }
        for g in panel
            .child_elements()
            .filter(|g| g.value().name() == "g" && visible(*g))
        {
            let cells: Vec<_> = g
                .child_elements()
                .filter(|e| e.value().name() == "text" && visible(*e))
                .map(|t| visible_heading(t, &empty))
                .filter(|s| !s.is_empty())
                .collect();
            if cells.len() >= 3 {
                rows.push(cells);
            }
        }
        let labels = rows
            .iter()
            .find(|row| row.iter().any(|s| s.chars().any(char::is_alphabetic)))?
            .len();
        rows.retain(|row| row.len() == labels || row.len() == 2 * labels);
        if !rows
            .iter()
            .any(|r| r.iter().all(|v| v.parse::<f64>().is_ok_and(f64::is_finite)))
        {
            return None;
        }
        let legend: Vec<_> = panel
            .child_elements()
            .filter(|e| e.value().name() == "text" && visible(*e))
            .map(|e| visible_heading(e, &empty))
            .filter(|s| s.chars().any(char::is_alphabetic))
            .collect();
        if !legend.is_empty() {
            rows.insert(0, legend);
        }
    } else {
        for r in panel
            .child_elements()
            .filter(|r| named(*r, "spec-row") && visible(*r))
        {
            let cell = |key: &str| {
                r.child_elements()
                    .find(|c| named(*c, key) && visible(*c))
                    .map(|e| visible_heading(e, &empty))
            };
            let name = cell("spec-name")?;
            let score = cell("spec-score")?;
            if name.is_empty() || !score.parse::<f64>().ok()?.is_finite() {
                return None;
            }
            rows.push(vec![name, score]);
        }
    }
    (rows.len() >= 2).then(|| {
        rows.iter()
            .map(|r| r.join(" "))
            .collect::<Vec<_>>()
            .join("\n\n")
    })
}

// Use accessible bar labels only when the chart names the selected figure
// heading. Reading every SVG text node would repeat axis ticks and values.
fn bar_labels(heading: ElementRef, text: &str) -> Option<String> {
    let figure = heading.parent().and_then(ElementRef::wrap)?;
    if figure.value().name() != "figure" || figure.child_elements().next() != Some(heading) {
        return None;
    }
    let empty = HashSet::new();
    let visible = |e| !hidden_except_svg(e, true, &empty, false, false, None);
    let svg = figure
        .child_elements()
        .filter(|e| e.value().name() == "div" && visible(*e))
        .flat_map(|e| e.child_elements())
        .find(|e| {
            e.value().name() == "svg"
                && e.attr("role") == Some("img")
                && e.attr("aria-label") == Some(text)
                && visible(*e)
        })?;
    let labels: Vec<_> = svg
        .child_elements()
        .filter(|e| e.value().name() == "rect" && visible(*e))
        .filter_map(|bar| {
            bar.child_elements()
                .find(|t| t.value().name() == "title" && visible(*t))
        })
        .map(|t| visible_heading(t, &empty))
        .filter(|s| s.contains(char::is_alphabetic) && s.contains(|v: char| v.is_ascii_digit()))
        .collect();
    (labels.len() >= 2).then(|| labels.join("\n\n"))
}

// Static quotations sometimes sit behind an embed consent notice.
// Confirm the status link independently in a nearby visible paragraph.
fn quoted_status(panel: ElementRef) -> Option<String> {
    let quote = panel
        .child_elements()
        .find(|e| e.value().name() == "template")?
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "blockquote" && named(*e, "twitter-tweet"))?;
    let href = quote
        .child_elements()
        .find_map(|e| e.attr("href"))?
        .split('?')
        .next()?;
    if !href.contains("/status/") {
        return None;
    }
    let empty = HashSet::new();
    if !panel
        .next_siblings()
        .filter_map(ElementRef::wrap)
        .take(3)
        .any(|p| {
            p.value().name() == "p"
                && !hidden(p, true, &empty, false, false)
                && visible_heading(p, &empty).starts_with(href)
        })
    {
        return None;
    }
    let p = quote.child_elements().next()?;
    if p.value().name() != "p"
        || hidden(quote, true, &empty, false, false)
        || hidden(p, true, &empty, false, false)
    {
        return None;
    }
    Some(visible_heading(quote, &empty))
}

// A related article below the footer can outscore the primary photo story.
// Follow the winning article up to the enclosing article's direct child.
fn enclosing_photo_story(article: ElementRef, passages: &[Passage]) -> Option<String> {
    if article.value().name() != "article" {
        return None;
    }
    let branch = std::iter::once(article)
        .chain(article.ancestors().filter_map(ElementRef::wrap))
        .find(|n| {
            n.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| p.value().name() == "article")
        })?;
    let footer = branch
        .prev_siblings()
        .filter_map(ElementRef::wrap)
        .find(|n| n.value().name() == "footer")?;
    let section = footer
        .prev_siblings()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "section" && article_body(*e))?;
    let mut story = passages
        .iter()
        .filter(|p| p.paragraph && p.unlinked && p.body == Some(section.id()));
    let p = story.next()?;
    (story.next().is_none()
        && p.text.chars().nth(79).is_some()
        && section
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|e| e.value().name() == "img"))
    .then(|| p.text.clone())
}

// A legal brief can put the summary below the headline, followed by a
// separate row of statute references interspersed with navigation links.
fn statutory_references(paragraph: ElementRef) -> Option<String> {
    let block = paragraph.parent().and_then(ElementRef::wrap)?;
    if !block
        .prev_siblings()
        .find_map(ElementRef::wrap)
        .is_some_and(|h| h.value().name() == "h1")
    {
        return None;
    }
    let row = next_element(block)?;
    let pills = row
        .child_elements()
        .find(|e| e.value().classes().any(|c| c.ends_with("-statute-pills")))?;
    let empty = HashSet::new();
    let visible = |e| !hidden(e, true, &empty, false, false) && !access_marker(e);
    if !visible(row) || !visible(pills) {
        return None;
    }
    let refs: Vec<_> = pills
        .child_elements()
        .filter(|e| {
            e.value().name() == "span" && visible(*e) && e.child_elements().next().is_none()
        })
        .map(|e| visible_heading(e, &empty))
        .filter(|s| s.starts_with('•') && s.bytes().any(|b| b.is_ascii_digit()))
        .collect();
    (!refs.is_empty()).then(|| refs.join("\n\n"))
}

// Some analyses identify affected companies in a label and a row of chips
// immediately before the explanation. Never include quote links or listings.
fn summary_chips(paragraph: ElementRef) -> Option<String> {
    let section = paragraph.parent().and_then(ElementRef::wrap)?;
    let summary = section.prev_siblings().find_map(ElementRef::wrap)?;
    if summary.value().name() != "div"
        || !summary.value().classes().any(|c| c.ends_with("Summary"))
        || hidden(summary, true, &HashSet::new(), false, false)
    {
        return None;
    }
    let part = |e: ElementRef, suffix: &str| {
        e.value().name() == "span"
            && e.value().classes().any(|c| c.ends_with(suffix))
            && !hidden(e, true, &HashSet::new(), false, false)
    };
    let mut children = summary.child_elements();
    let label = children.next()?;
    let chips = children.next()?;
    if children.next().is_some()
        || !part(label, "__label")
        || label.child_elements().next().is_some()
        || !part(chips, "__chips")
    {
        return None;
    }
    let mut labels = vec![normalize(&label.text().collect::<String>())];
    for chip in chips.child_elements() {
        if !part(chip, "__chip") || chip.child_elements().next().is_some() {
            return None;
        }
        labels.push(normalize(&chip.text().collect::<String>()));
    }
    (labels.len() > 1 && labels.iter().all(|s| !s.is_empty())).then(|| labels.join(" "))
}

// Some editors use an h1 before each buy/sell pair. Keep the label at
// rendering time only, so it cannot promote a quote widget to story status.
fn rate_heading(p: ElementRef, text: &str) -> Option<String> {
    if text.len() > 110 || !text.contains(':') || !text.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let heading = p.prev_siblings().find_map(ElementRef::wrap)?;
    if heading.value().name() != "h1" || !plain_data(heading) {
        return None;
    }
    let other = next_element(p)?;
    if other.value().name() != "p"
        || !plain_data(other)
        || !other.text().any(|s| s.bytes().any(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let start = heading.prev_siblings().filter_map(ElementRef::wrap).nth(2);
    if ![start, next_element(other)]
        .into_iter()
        .flatten()
        .any(|e| e.value().name() == "h1")
    {
        return None;
    }
    let label = normalize(&heading.text().collect::<String>());
    (!label.is_empty()).then_some(label)
}

fn plain_data(e: ElementRef) -> bool {
    e.child_elements().next().is_none() && public_element(e)
}
// A main column may share a wrapper with a sidebar, or sit in an old
// layout table. Recover only one sustained run of visible editorial prose.
fn wrapped_reporting(doc: &Html) -> Option<String> {
    let selector = scraper::Selector::parse(r#"div.content[class~="sidebar" i]:has(h1) div:has(> p), article article[data-t-area="article_body"] table table td:has(> p)"#).ok()?;
    let headings = scraper::Selector::parse("h1").ok()?;
    if doc
        .select(&headings)
        .filter(|e| e.text().any(|t| !t.trim().is_empty()))
        .count()
        > 1
    {
        return None;
    }
    let mut found = None;
    let empty = HashSet::new();
    let completed =
        std::cell::LazyCell::new(|| stream::completed_segments(doc, &mut HashMap::new()));
    for column in doc.select(&selector) {
        if column
            .ancestors()
            .filter_map(ElementRef::wrap)
            .chain([column])
            .any(|e| {
                (hidden_control(e)
                    && !(column.value().name() == "td"
                        && e.value().name() == "div"
                        && e.attr("hidden").is_some()
                        && e.attr("style").is_none()
                        && e.attr("aria-hidden").is_none()
                        && e.attr("inert").is_none()
                        && e.attr("id").is_some_and(|id| completed.contains(id))))
                    || access_marker(e)
                    || matches!(
                        e.value().name(),
                        "aside" | "nav" | "footer" | "template" | "form" | "dialog"
                    )
                    || id_or_class(e).any(|v| RESTRICTED.is_match(v))
            })
        {
            continue;
        }
        let mut paragraphs = Vec::new();
        for p in column
            .child_elements()
            .filter(|e| e.value().name() == "p" && public_element(*e))
        {
            if p.descendants()
                .filter_map(ElementRef::wrap)
                .any(|e| matches!(e.value().name(), "a" | "button" | "iframe" | "script"))
            {
                continue;
            }
            let text = visible_heading(p, &empty);
            if text.starts_with("免责声明") {
                break;
            }
            if !text.is_empty() {
                paragraphs.push(text);
            }
        }
        if paragraphs
            .iter()
            .filter(|s| s.chars().nth(54).is_some())
            .take(4)
            .count()
            < 4
        {
            continue;
        }
        let text = paragraphs.join("\n\n");
        if text.chars().nth(349).is_none() {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(text);
    }
    found
}

fn public_element(e: ElementRef) -> bool {
    !hidden_control(e) && !access_marker(e) && !hidden(e, true, &HashSet::new(), false, false)
}

// Div-based comparisons put column names immediately below a heading.
// Attach each short numeric cell to its own column name and retained row.
fn comparison_row(p: ElementRef, text: &str) -> Option<String> {
    if !text.ends_with('%') || text.len() > 100 {
        return None;
    }
    let row = p.parent().and_then(ElementRef::wrap)?;
    let grid = row.parent().and_then(ElementRef::wrap)?;
    if row.value().name() != "div"
        || row.child_elements().next() != Some(p)
        || grid.value().name() != "div"
    {
        return None;
    }
    let mut items = grid.child_elements();
    if items.next()?.value().name() != "h3" {
        return None;
    }
    let header = items.next()?;
    if header.value().name() != "div" || !public_element(header) {
        return None;
    }
    let mut values = row.child_elements().skip(1);
    let mut cells = Vec::new();
    for key in header.child_elements() {
        let wrapper = values.next()?;
        if key.value().name() != "div"
            || !plain_data(key)
            || wrapper.value().name() != "div"
            || !public_element(wrapper)
            || wrapper.child_elements().nth(1).is_some()
        {
            return None;
        }
        let cell = wrapper.child_elements().next()?;
        if cell.value().name() != "p" || !plain_data(cell) {
            return None;
        }
        let label = normalize(&key.text().collect::<String>());
        let value = normalize(&cell.text().collect::<String>());
        if label.is_empty() || value.len() > 20 || !value.bytes().any(|b| b.is_ascii_digit()) {
            return None;
        }
        cells.push(format!("{label}: {value}"));
    }
    (cells.len() >= 2 && values.next().is_none()).then(|| cells.join(" | "))
}

// Some editors mark the closing statistics as a sequence of top-level
// headings. Only accept a terminal run of plain, visible numeric facts.
fn closing_figures(last: ElementRef) -> Option<String> {
    let mut facts = Vec::new();
    for e in last.next_siblings().filter_map(ElementRef::wrap) {
        // A stray closing paragraph after a block creates an empty p in HTML5.
        if e.value().name() == "p" && e.first_child().is_none() {
            continue;
        }
        if e.value().name() != "h1"
            || e.child_elements().next().is_some()
            || hidden(e, true, &HashSet::new(), false, false)
            || access_marker(e)
        {
            return None;
        }
        let text = normalize(&e.text().collect::<String>());
        if !text.starts_with(char::is_numeric) || !text.contains(char::is_alphabetic) {
            return None;
        }
        facts.push(text);
    }
    (facts.len() >= 3 && facts.iter().any(|f| f.contains('%'))).then(|| facts.join("\n\n"))
}

fn paired_preview(first: ElementRef, second: ElementRef) -> bool {
    let single = |e: ElementRef| {
        e.value().name() == "div" && e.child_elements().map(|p| p.value().name()).eq(["p"])
    };
    first
        .attr("class")
        .is_some_and(|v| !v.trim().is_empty() && Some(v) == second.attr("class"))
        && next_element(first) == Some(second)
        && single(first)
        && single(second)
        && next_element(second).is_some_and(|control| {
            control
                .child_elements()
                .map(|e| e.value().name())
                .eq(["button"])
        })
}

fn confirmed_story(
    passages: &[Passage],
    doc: &Html,
    winner: NodeId,
) -> Option<(NodeId, Option<NodeId>, Option<NodeId>)> {
    let element = |id| doc.tree.get(id).and_then(ElementRef::wrap);
    let prefix = std::cell::LazyCell::new(|| {
        let desc = open_graph(doc.root_element(), "og:description")?.trim();
        let text = normalize(&desc.chars().take(50).collect::<String>()).replace('’', "'");
        text.chars().nth(39).map(|_| text)
    });
    let cards =
        std::cell::LazyCell::new(|| element(winner).is_some_and(competing_panels::headline_cards));
    let mut candidate = None;
    for (i, p) in passages.iter().enumerate() {
        if p.score == 0 || p.text.len() < 40 || p.groups.contains(&winner) {
            continue;
        }
        let Some(&group) = p.groups.first() else {
            continue;
        };
        let node = element(group)?;
        // A single paragraph can hold the full report, including line
        // breaks. Prefer it over a list only when its opening matches.
        let confirmed_opening = p.paragraph
            && p.unlinked
            && p.article == Some(group)
            && node.value().name() == "article"
            && *cards
            && prefix.as_deref().is_some_and(|s| p.text.starts_with(s));
        let target = if (p.body == Some(group)
            && node.attr("id") == Some("articleBody")
            && article_body(node))
            || confirmed_opening
        {
            group
        } else if let Some(article) = p
            .article
            .filter(|_| element(p.id).is_some_and(|e| named(e, "lead")))
        {
            if !passages[i + 1..].iter().take(5).any(|q| {
                q.article == Some(article)
                    && q.id != p.id
                    && q.score > 0
                    && q.text.contains(p.text.trim())
            }) {
                continue;
            }
            article
        } else if p.text.len() >= 500
            && named(node, "article-corps")
            && p.groups
                .get(1)
                .and_then(|g| element(*g))
                .is_some_and(|e| named(e, "prose"))
        {
            let desc = prefix.as_ref()?;
            if !passages[..i].iter().rev().take(5).any(|q| {
                q.groups.first() == p.groups.get(1)
                    && q.score > 0
                    && q.text.replace('’', "'").contains(desc)
            }) {
                continue;
            }
            return Some((group, p.article, p.body));
        } else {
            continue;
        };
        if p.text.contains(prefix.as_ref()?) {
            if candidate.is_some_and(|(other, _, _)| other != target) {
                return None;
            }
            candidate = Some((target, p.article, p.body));
        }
    }
    candidate
}

// Year reviews are often split across several independently scored columns.
// Only join already-filtered prose with consecutive month headings and the
// same wrapper class as the winning block. A calendar link list is not prose.
fn chronological_columns(
    winner: ElementRef,
    passages: &[Passage],
    doc: &Html,
) -> Option<HashSet<NodeId>> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let first = winner.child_elements().next()?;
    if !heading_tag(first.value().name()) || !MONTHS.contains(&first.text().next()?.trim()) {
        return None;
    }
    let class = winner.value().classes().next()?;
    let mut blocks = HashSet::new();
    let mut next = 0;
    let mut prose = 0;
    for p in passages {
        let Some(&group) = p.groups.first() else {
            continue;
        };
        if blocks.contains(&group) && p.paragraph && p.score > 0 && p.text.chars().nth(49).is_some()
        {
            prose += 1;
        }
        if p.text.len() > 9 || MONTHS.get(next) != Some(&p.text.as_str()) {
            continue;
        }
        let heading = doc.tree.get(p.id).and_then(ElementRef::wrap)?;
        let parent = heading.parent().and_then(ElementRef::wrap)?;
        if heading.value().name() != first.value().name()
            || parent.id() != group
            || !named(parent, class)
        {
            continue;
        }
        if !blocks.contains(&group) {
            if !blocks.is_empty() && prose < 2 {
                return None;
            }
            prose = 0;
            blocks.insert(group);
        }
        next += 1;
    }
    (blocks.len() >= 3 && blocks.contains(&winner.id()) && prose >= 2).then_some(blocks)
}

static ACCESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[-_\s])(?:restricted|paid|paywall(?:ed)?|lock(?:ed)?|(?:subscriber|subscription|member)s?[-_](?:only|required))(?:$|[-_\s])").unwrap()
});

// Extra reporting must be clearly public, including its enclosing region.
fn restricted_region(e: ElementRef) -> bool {
    access_marker(e)
        || id_or_class(e).any(|s| RESTRICTED.is_match(s) || ACCESS.is_match(s))
        || e.value().attrs().any(|(key, value)| {
            key.starts_with("data-")
                && ACCESS.is_match(key)
                && value.trim() != "0"
                && !value.trim().eq_ignore_ascii_case("false")
        })
}

// Match two prose columns without treating all their siblings as part of
// the article. Only passages which already passed visibility checks qualify.
fn paired_column(winner: ElementRef, completed: &HashSet<&str>) -> Option<NodeId> {
    let parent = winner.parent().and_then(ElementRef::wrap)?;
    // A public opening, an in-page expand control and the selected copy.
    // Only the opening can be added here. Never open a collapsed panel.
    let partner = if named(winner, "hidden-content") && named(parent, "article-content") {
        let mut before = winner.prev_siblings().filter_map(ElementRef::wrap);
        let control = before.next()?;
        let lead = before.next()?;
        if !named(lead, "display-content") {
            return None;
        }
        let mut expands = false;
        for e in control.descendants().filter_map(ElementRef::wrap) {
            let tag = e.value().name();
            if unrelated_detail(e)
                || restricted_region(e)
                || matches!(tag, "h1" | "article" | "p")
                || e.attr("role") == Some("heading")
                || heading_tag(tag)
                || e.attr("disabled").is_some()
                || e.attr("aria-disabled") == Some("true")
                || ["onclick", "data-href", "data-url"]
                    .iter()
                    .any(|key| e.attr(key).is_some())
                || ["data-target", "data-bs-target"].iter().any(|key| {
                    e.attr(key).is_some_and(|v| {
                        winner.attr("id") != v.strip_prefix('#') || !v.starts_with('#')
                    })
                })
                || e.attr("aria-controls")
                    .is_some_and(|v| winner.attr("id") != Some(v))
                || e.attr("href")
                    .is_some_and(|s| !matches!(s, "" | "#" | "javascript:;"))
            {
                return None;
            }
            expands |= named(e, "look-all") || named(e, "show-more") || named(e, "read-more");
        }
        expands.then_some(lead)?
    } else {
        stream::continuation(winner, completed)?
    };
    for key in ["data-article-id", "itemid", "data-page-url", "data-url"] {
        if winner.attr(key) != partner.attr(key) {
            return None;
        }
    }
    for part in [winner, partner] {
        if part.value().name() != "div"
            || !part.child_elements().all(|c| c.value().name() == "p")
            || part.child_elements().nth(1).is_none()
            || part
                .descendants()
                .filter_map(ElementRef::wrap)
                .any(|n| unrelated_detail(n) || restricted_region(n))
            || part
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|n| restricted_region(n) || noneditorial_detail(n))
        {
            return None;
        }
    }
    Some(partner.id())
}

fn select_body(
    mut passages: Vec<Passage>,
    layout: &layout_recovery::Page<'_>,
    retry: bool,
    heading: Option<&str>,
    preferred: Option<NodeId>,
    page: Option<(ElementRef, &str)>,
    completed: &HashSet<&str>,
) -> String {
    let doc = layout.doc;
    // A list of clipped stories can collectively outscore a full article.
    // Require a separate linked heading in the same list item.
    passages.retain(|p| {
        if standalone_widget(&p.text) {
            return false;
        }
        if !p.paragraph || !(p.text.ends_with("...") || p.text.ends_with('…')) {
            return true;
        }
        !doc.tree
            .get(p.id)
            .and_then(ElementRef::wrap)
            .is_some_and(|e| {
                e.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|li| li.value().name() == "li")
                    && e.prev_siblings()
                        .find_map(ElementRef::wrap)
                        .is_some_and(|h| {
                            matches!(h.value().name(), "h2" | "h3" | "h4")
                                && h.child_elements().any(|a| {
                                    a.value().name() == "a"
                                        && a.attr("href")
                                            .is_some_and(|v| !v.is_empty() && !v.starts_with('#'))
                                })
                        })
            })
    });
    layout.deduplicate_lead(&mut passages);
    responsive::group(&mut passages, doc);
    let article_page = heading.is_some();
    // A compact report may consist entirely of linked entities with
    // figures. Never give those links the power to displace actual prose.
    if !passages.iter().any(|p| p.score > 0) {
        for p in passages
            .iter_mut()
            .filter(|p| p.supporting_list_item && p.text.contains(char::is_numeric))
        {
            p.score = 1;
        }
    }
    let mut scores = HashMap::new();
    let mut winner = None;
    let mut high = 0;
    for (index, p) in passages.iter().enumerate().filter(|(_, p)| p.score > 0) {
        // Other articles must not win on size alone. Keep their passages
        // available for verified continuations inside the selected report.
        if preferred.is_some() && p.article.is_some() && p.article != preferred {
            continue;
        }
        // A clipped teaser can narrowly outscore the full text in a deeper
        // wrapper. Require a substantial common prefix in the same article.
        if p.article.is_some() && (p.text.ends_with("...") || p.text.ends_with('…')) {
            let prefix = p.text.trim_end_matches(['.', '…', '?']).trim_end();
            if prefix.chars().nth(59).is_some()
                && passages[index + 1..].iter().take(8).any(|q| {
                    q.article == p.article
                        && q.score > 0
                        && q.text.len() > p.text.len()
                        && q.text.starts_with(prefix)
                })
            {
                continue;
            }
        }
        // Score each declared body as a unit, regardless of wrapper depth.
        let groups = p.groups.iter().take(p.scoring_levels);
        for (i, id) in p
            .body
            .iter()
            .chain(groups.filter(|id| Some(**id) != p.body))
            .enumerate()
        {
            let total = scores.entry(*id).or_insert(0);
            *total += p.score * 4 / (i + 1);
            if *total > high {
                high = *total;
                winner = Some((*id, p.article, p.body))
            }
        }
    }
    let Some((id, article, body)) = winner else {
        return String::new();
    };
    let element = |id| doc.tree.get(id).and_then(ElementRef::wrap);
    let (id, body) = if let Some(primary) = body.and_then(|b| {
        split_report::primary_body(&passages, element(b)?, element(article?)?, layout)
    }) {
        // Do not let same-class grouping reattach the alternate report.
        passages.retain(|p| p.body != body);
        (primary, Some(primary))
    } else {
        (id, body)
    };
    // An unmarked panel can accumulate more points than the story. Only
    // reconsider already scored, visible content confirmed by the publisher.
    let (id, article, body) = if article.is_none() && body.is_none() {
        if let Some((group, owner)) = page
            .and_then(|(h, url)| story_focus::linked_neighbor(&passages, doc, element(id)?, h, url))
        {
            passages.retain(|p| p.article == Some(owner) && p.groups.contains(&group));
            (group, Some(owner), None)
        } else if let Some(group) = story_focus::streamed_post(&passages, layout, id, completed) {
            (group, None, None)
        } else {
            confirmed_story(&passages, doc, id).unwrap_or((id, article, body))
        }
    } else {
        (id, article, body)
    };
    if let Some(text) = article
        .and_then(element)
        .and_then(|a| enclosing_photo_story(a, &passages))
    {
        return text;
    }
    // Numbered galleries use their container as both body and article.
    // A separate, substantial article takes priority over a longer gallery.
    let mut story = None;
    if body == Some(id)
        && article == body
        && passages.iter().any(|p| {
            p.body == body
                && p.groups
                    .iter()
                    .take(3)
                    .filter_map(|g| element(*g))
                    .any(gallery_item)
        })
    {
        let mut counts = HashMap::new();
        for p in passages
            .iter()
            .filter(|p| p.score > 0 && p.paragraph && p.sentence)
        {
            let Some(a) = p.article.and_then(element) else {
                continue;
            };
            if a.value().name() != "article"
                || p.article == p.body
                || element(id).is_some_and(|g| g.ancestors().any(|n| n.id() == a.id()))
            {
                continue;
            }
            let Some(group) = p.body.or_else(|| p.groups.first().copied()) else {
                continue;
            };
            if element(group).is_some_and(|g| article_body(g) || named(g, "article-body")) {
                let count = counts.entry(group).or_insert(0);
                *count += 1;
                if *count == 3 {
                    story = Some((group, p.article, p.body));
                    break;
                }
            }
        }
    }
    let (id, article, body) = story.unwrap_or((id, article, body));
    // A list of short summaries can outweigh the detail beside it. Only
    // switch to visible, scored paragraphs of the matching detail layout.
    let feed = element(id).and_then(|e| {
        std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .find_map(|node| {
                if named(node, "section__list--col") {
                    Some("artikel__content")
                } else if named(node, "posts") && named(node, "news-list") {
                    Some("news-item_text")
                } else {
                    None
                }
            })
    });
    let (id, article, body) = feed
        .and_then(|detail| {
            passages
                .iter()
                .filter(|p| p.paragraph && p.score > 0)
                .filter_map(|p| {
                    let e = element(p.id)?.parent().and_then(ElementRef::wrap)?;
                    (named(e, detail)
                        && (if detail == "artikel__content" {
                            p.article.is_some()
                        } else {
                            e.parent()
                                .and_then(ElementRef::wrap)
                                .is_some_and(|p| named(p, "news-item-detail"))
                        }))
                    .then_some((e.id(), p.article, p.body))
                })
                .max_by_key(|(id, _, _)| scores.get(id).copied().unwrap_or(0))
        })
        .unwrap_or((id, article, body));
    // On market pages, many short quote rows can outscore a company profile.
    // Only prefer an already visible, scored description within the same layout.
    if let Some(layout) = element(id)
        .and_then(|e| {
            std::iter::once(e)
                .chain(e.ancestors().filter_map(ElementRef::wrap))
                .find(|v| named(*v, "overviewStats"))
        })
        .and_then(|e| {
            e.ancestors()
                .filter_map(ElementRef::wrap)
                .find(|v| v.attr("id") == Some("main-content-wrapper"))
        })
    {
        if let Some(profile) = passages.iter().find(|p| {
            p.paragraph
                && p.score > 0
                && element(p.id).is_some_and(|v| {
                    v.attr("id")
                        .is_some_and(|id| id.starts_with("company-overview-description-"))
                        && v.ancestors().any(|a| a.id() == layout.id())
                })
        }) {
            return profile.text.clone();
        }
    }
    // A nested winner and a direct paragraph can be too far apart to share a
    // scoring group, even though both belong to the same explicit article.
    let deep_article = article.filter(|article| {
        element(id).is_some_and(|winner| {
            winner
                .ancestors()
                .filter_map(ElementRef::wrap)
                .skip(2)
                .any(|ancestor| ancestor.id() == *article)
        })
    });
    // One detailed slide can win on its own. Keep its sibling slides together
    // so a longer caption does not hide the rest of the gallery.
    let slide_list = element(id)
        .filter(|e| inline::slide_item(e.value()))
        .and_then(|e| e.parent())
        .map(|p| p.id());
    // Inline links can separate repeated articleBody sections. Require
    // the same class, a shared article parent and no independent scope.
    let marked_parent = |id| {
        let e = element(id)?;
        let parent = e.parent().and_then(ElementRef::wrap)?;
        if !article_body(e) {
            return None;
        }
        match e.value().name() {
            "p" => Some((parent.id(), None)),
            "section"
                if parent.value().name() == "article"
                    && e.attr("itemscope").is_none()
                    && e.attr("itemtype").is_none() =>
            {
                Some((
                    parent.id(),
                    Some(e.attr("class").filter(|c| !c.is_empty())?),
                ))
            }
            _ => None,
        }
    };
    let marked_group = body.and_then(marked_parent);
    // Some editors split a single article into repeated nested articles,
    // sometimes with an extra wrapper per segment. A separately headed
    // article or a single teaser paragraph is not a continuation.
    let mut segments = HashSet::new();
    if let Some(anchor) = article
        .filter(|_| article_page && (body.is_none() || body == article))
        .and_then(element)
    {
        if let Some(class) = anchor.attr("class").filter(|c| {
            !c.trim().is_empty()
                && anchor
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|a| a.value().name() == "article")
        }) {
            let mut counts = HashMap::new();
            for p in &passages {
                if let Some(id) = p.article.filter(|_| {
                    (p.body.is_none() || p.body == p.article)
                        && p.paragraph
                        && p.score > 0
                        && p.unlinked
                }) {
                    *counts.entry(id).or_insert(0) += 1;
                }
            }
            for (id, count) in counts {
                let Some(part) =
                    element(id).filter(|a| count >= 2 && a.attr("class") == Some(class))
                else {
                    continue;
                };
                let siblings = part.parent() == anchor.parent()
                    || part
                        .parent()
                        .and_then(ElementRef::wrap)
                        .zip(anchor.parent().and_then(ElementRef::wrap))
                        .is_some_and(|(a, b)| {
                            a.value().name() == "div"
                                && b.value().name() == "div"
                                && a.attr("class").is_some()
                                && a.attr("class") == b.attr("class")
                                && a.parent() == b.parent()
                        });
                if siblings
                    && part
                        .descendants()
                        .filter_map(ElementRef::wrap)
                        // A short label can precede a separate story's headline.
                        .find(|e| {
                            let tag = e.value().name();
                            tag == "h1"
                                || heading_tag(tag)
                                || tag == "p"
                                    && e.text()
                                        .flat_map(str::chars)
                                        .filter(|c| !c.is_whitespace())
                                        .nth(39)
                                        .is_some()
                        })
                        .is_some_and(|e| e.value().name() == "p")
                {
                    segments.insert(id);
                }
            }
            if !segments.contains(&anchor.id()) || segments.len() < 2 {
                segments.clear();
            }
        }
    }
    // Long lists of prose can split the body across multiple list items.
    // Ignore ordinary navigation, teaser lists and single-paragraph items.
    let mut prose_items = HashMap::new();
    if let Some(list) = element(id)
        .filter(|e| e.value().name() == "li" && body.is_none())
        .and_then(|e| e.parent())
        .and_then(ElementRef::wrap)
        .filter(|e| {
            matches!(e.value().name(), "ul" | "ol")
                && e.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|p| p.value().name() == "article" || named(p, "article"))
        })
    {
        for p in &passages {
            if p.paragraph && p.unlinked && p.score > 0 && p.text.chars().nth(99).is_some() {
                if let Some(item) = element(p.id)
                    .and_then(|p| p.parent())
                    .and_then(ElementRef::wrap)
                    .filter(|e| e.value().name() == "li" && e.parent() == Some(*list))
                {
                    *prose_items.entry(item.id()).or_insert(0) += 1;
                }
            }
        }
        prose_items.retain(|_, count| *count >= 3);
        if !prose_items.contains_key(&id) {
            prose_items.clear();
        }
    }
    // Expand a preceding prose section as a unit. Applying the introduction
    // threshold line by line drops short questions between long paragraphs.
    let mut earlier_sections = HashMap::new();
    if let Some(section) = element(id)
        .filter(|s| s.value().name() == "section" && body.is_none() && named(*s, "content-section"))
    {
        for p in &passages {
            if p.groups.first() == Some(&id) {
                break;
            }
            if p.paragraph
                && p.unlinked
                && p.score > 0
                && p.article == article
                && p.body.is_none()
                && p.text.chars().nth(90).is_some()
            {
                if let Some(other) = p.groups.first().copied().and_then(element).filter(|e| {
                    e.value().name() == "section"
                        && e.parent() == section.parent()
                        && named(*e, "content-section")
                }) {
                    *earlier_sections.entry(other.id()).or_insert(0) += 1;
                }
            }
        }
        earlier_sections.retain(|_, count| *count >= 3);
    }
    // A nested lead and an ad slot can precede the longer prose column.
    if let Some(previous) = element(id)
        .filter(|e| {
            body.is_none()
                && e.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|parent| named(parent, "post-prose"))
        })
        .and_then(|e| e.prev_siblings().find_map(ElementRef::wrap))
        .filter(|e| e.child_elements().any(|child| named(child, "ad-slot")))
    {
        earlier_sections.insert(previous.id(), 1);
    }
    // Adjacent article text columns can split a story mid-section. Keep
    // the opening column as a unit, including paragraphs with few stopwords.
    if let Some(previous) = element(id)
        .filter(|e| body.is_none() && named(*e, "articleText"))
        .and_then(|e| e.prev_siblings().find_map(ElementRef::wrap))
        .filter(|e| named(*e, "articleText"))
    {
        let count = passages
            .iter()
            .filter(|p| {
                p.groups.first() == Some(&previous.id())
                    && p.paragraph
                    && p.unlinked
                    && p.score > 0
                    && p.text.chars().nth(79).is_some()
            })
            .take(2)
            .count();
        if count == 2 {
            earlier_sections.insert(previous.id(), count);
        }
    }
    // A full executive summary may precede the analysis in a separate column.
    // Require multiple long paragraphs under one heading, not link cards.
    if let Some(summary) = element(id)
        .filter(|e| {
            article.is_some()
                && body.is_none()
                && e.value().classes().any(|c| c.starts_with("prose-"))
        })
        .and_then(|e| e.prev_siblings().find_map(ElementRef::wrap))
        .filter(|e| {
            e.value().name() == "div"
                && e.child_elements()
                    .next()
                    .is_some_and(|h| h.value().name() == "h2")
        })
    {
        let count = passages
            .iter()
            .filter(|p| {
                p.article == article
                    && p.body.is_none()
                    && p.paragraph
                    && p.score > 0
                    && p.unlinked
                    && p.groups.get(1) == Some(&summary.id())
                    && p.text.chars().nth(99).is_some()
            })
            .take(3)
            .count();
        if count >= 3 {
            earlier_sections.insert(summary.id(), count);
        }
    }
    // Sequentially numbered prose blocks often straddle inline media.
    let numbered = element(id)
        .filter(|_| article_page && body.is_none())
        .and_then(|e| {
            let wrapper = e.parent().and_then(ElementRef::wrap)?;
            wrapper.attr("id")?.strip_prefix("paragraph-")?;
            let class = e.attr("class").filter(|v| !v.trim().is_empty())?;
            let parent = wrapper.parent()?;
            let mut sections = HashSet::new();
            for sibling in parent.children().filter_map(ElementRef::wrap) {
                let Some(n) = sibling
                    .attr("id")
                    .and_then(|v| v.strip_prefix("paragraph-"))
                    .and_then(|n| n.parse::<usize>().ok())
                else {
                    continue;
                };
                if n != sections.len() + 1 {
                    return None;
                }
                let inner = sibling
                    .child_elements()
                    .find(|v| v.attr("class") == Some(class))?;
                sections.insert(inner.id());
            }
            (sections.len() > 1 && sections.contains(&id)).then_some(sections)
        });
    // An inline ad can split one story across sibling prose containers.
    let prose_parent = element(id)
        .filter(|e| named(*e, "prose"))
        .and_then(|e| e.parent().and_then(ElementRef::wrap))
        .filter(|e| named(*e, "article-body"));
    // Imported copy may keep its own article wrapper in the opening column.
    // Only join a single untitled story across an explicit non-prose break.
    let nested_opening = prose_parent.and_then(|parent| {
        let mut columns = parent.child_elements();
        let first = columns.next()?;
        if !named(first, "prose")
            || !named(columns.next()?, "not-prose")
            || columns.next()?.id() != id
            || access_marker(first)
        {
            return None;
        }
        let mut articles = first
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| e.value().name() == "article");
        let inner = articles.next()?;
        if articles.next().is_some()
            || inner
                .descendants()
                .filter_map(ElementRef::wrap)
                .any(|e| matches!(e.value().name(), "h1" | "form") || access_marker(e))
        {
            return None;
        }
        let details = inner.child_elements().find(|e| named(*e, "news-details"))?;
        let container = details.child_elements().find(|e| {
            e.value().name() == "div"
                && e.child_elements()
                    .filter(|v| {
                        v.value().name() == "p" && v.text().any(|s| s.chars().nth(99).is_some())
                    })
                    .take(3)
                    .count()
                    == 3
        })?;
        Some(container.id())
    });
    // A publisher can wrap each paragraph independently, with the image
    // in the first wrapper. Restrict grouping to the same series of wrappers.
    let series = element(id)
        .and_then(|e| e.parent().and_then(ElementRef::wrap))
        .filter(|e| named(*e, "paragraph"))
        .and_then(|e| e.parent())
        .map(|n| n.id());
    // A chart may separate matching prose sections in one rich-text editor.
    // Group only direct, visible prose with the same section formatting.
    let rich_section = |id| {
        let e = element(id)?;
        if e.value().name() != "section" || access_marker(e) {
            return None;
        }
        let parent = e.parent().and_then(ElementRef::wrap)?;
        let editor = parent.parent().and_then(ElementRef::wrap)?;
        (parent.value().name() == "section" && named(editor, "rich_media_content"))
            .then_some((parent.id(), e.attr("style")?))
    };
    if let Some(columns) = element(id).and_then(|e| chronological_columns(e, &passages, doc)) {
        earlier_sections.extend(columns.into_iter().map(|id| (id, 1)));
    }
    let rich_group = rich_section(id);
    let paired = if article.is_some() && body.is_none() {
        element(id).and_then(|e| paired_column(e, completed))
    } else {
        None
    };
    // Some expanded panels repeat their preview verbatim. Do not import
    // a paragraph if the selected column already supplies it.
    let continuation = paired.map(|group| {
        let selected_text: HashSet<_> = passages
            .iter()
            .filter(|p| p.groups.first() == Some(&id))
            .map(|p| p.text.as_str())
            .collect();
        passages
            .iter()
            .filter(|p| {
                p.groups.first() == Some(&group)
                    && p.article == article
                    && p.body.is_none()
                    && p.paragraph
                    && (p.unlinked || p.score > 0 && p.sentence)
                    && !selected_text.contains(p.text.as_str())
            })
            .map(|p| p.id)
            .collect::<HashSet<_>>()
    });
    let continuation = continuation.or_else(|| {
        if article.is_none() || body.is_some() || page.is_none() {
            return None;
        }
        collections_report::post_widgets(&mut passages, element(id)?, layout, heading?)
    });
    let continuation = continuation.or_else(|| {
        let owner = preferred.filter(|id| article == Some(*id))?;
        split_report::continuation(&passages, doc, owner, heading?, page?.1)
    });
    let continuation = continuation.or_else(|| split_report::sections(&passages, id, layout));
    let continuation = continuation
        .or_else(|| split_report::confirmed_sections(&mut passages, id, layout, page?.0));
    let belongs = |p: &Passage| {
        if continuation.as_ref().is_some_and(|set| set.contains(&p.id)) {
            return true;
        }
        if rich_group.is_some()
            && p.paragraph
            && p.unlinked
            && p.sentence
            && p.article == article
            && p.body == body
            && p.groups.first().copied().and_then(rich_section) == rich_group
        {
            return true;
        }
        if series.is_some()
            && p.paragraph
            && p.article == article
            && p.body == body
            && p.groups.get(2) == series.as_ref()
            && p.groups
                .get(1)
                .copied()
                .and_then(element)
                .is_some_and(|e| named(e, "paragraph"))
        {
            return true;
        }
        if p.paragraph
            && p.article == article
            && p.body == body
            && numbered
                .as_ref()
                .is_some_and(|s| p.groups.first().is_some_and(|g| s.contains(g)))
        {
            return true;
        }
        if !earlier_sections.is_empty()
            && p.article == article
            && p.body.is_none()
            && (p.unlinked || p.paragraph)
            && p.groups
                .iter()
                .take(2)
                .any(|id| earlier_sections.contains_key(id))
        {
            return true;
        }
        if !prose_items.is_empty()
            && p.paragraph
            && p.groups
                .first()
                .is_some_and(|id| prose_items.contains_key(id))
        {
            return true;
        }
        if p.paragraph
            && (p.body.is_none() || p.body == p.article)
            && p.article.is_some_and(|id| segments.contains(&id))
        {
            return true;
        }
        if let Some(body) = body {
            return p.article == article
                && (p.body == Some(body)
                    || marked_group
                        .is_some_and(|parent| p.body.and_then(marked_parent) == Some(parent)));
        }
        let direct_prose = p.sentence
            && deep_article.is_some_and(|article| {
                element(p.id).is_some_and(|e| {
                    e.value().name() == "p"
                        && e.parent().is_some_and(|parent| parent.id() == article)
                })
            });
        (p.paragraph && p.article == Some(id))
            || direct_prose
            || slide_list.is_some_and(|list| {
                p.prose_group
                    .and_then(element)
                    .filter(|e| inline::slide_item(e.value()))
                    .is_some_and(|e| e.parent().is_some_and(|parent| parent.id() == list))
            })
            || p.groups
                .iter()
                .take(p.scoring_levels)
                .any(|group| *group == id)
    };
    let mut content = passages.iter().enumerate().filter(|(_, p)| {
        (p.score > 0 || (p.supporting_list_item && p.article == article && p.groups.contains(&id)))
            && belongs(p)
    });
    let Some((first, first_passage)) = content.next() else {
        return String::new();
    };
    let mut last = first;
    let mut hits = 0;
    let mut count = 0;
    for (i, passage) in std::iter::once((first, first_passage)).chain(content) {
        last = i;
        if passage.stopword_hits > 2 {
            hits += passage.stopword_hits;
            count += 1;
        }
    }
    if retry {
        // A breadcrumb wrapper can enclose an entire rich-text editor.
        let editor = |p: &Passage| {
            element(p.id)?
                .parent()
                .and_then(ElementRef::wrap)
                .filter(|e| named(*e, "ck-content"))
                .map(|e| e.id())
        };
        let site = article.is_some()
            && element(first_passage.id).is_some_and(|e| {
                e.ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|a| a.value().classes().any(|name| site_setting(a, name)))
            });
        let layout_story = site
            || body.and_then(element).is_some_and(|e| {
                reading::region(e)
                    || layout_body(e)
                    || e.ancestors()
                        .filter_map(ElementRef::wrap)
                        .any(|a| a.value().classes().any(|name| ad_layout(a, name)))
            });
        let mut prose = passages[first..=last].iter().filter(|p| {
            p.score > 0
                && p.unlinked
                && belongs(p)
                && (p.article.is_some() || p.body.is_some() || editor(p).is_some())
                && (layout_story
                    && p.text.chars().nth(64).is_some()
                    && (p.text.contains(['。', '！', '？'])
                        || p.text.chars().any(|c| matches!(c, 'ก'..='๛')))
                    || p.text.chars().nth(99).is_some() && p.text.contains(SENTENCE_ENDS))
                && element(p.id).is_some_and(|e| e.value().name() == "p")
        });
        if !prose.next().is_some_and(|first| {
            let layout = layout_story
                || element(first.id).is_some_and(|e| {
                    e.ancestors().filter_map(ElementRef::wrap).any(|ancestor| {
                        ancestor.value().name() == "form"
                            || matches!(ancestor.value().name(), "div" | "section")
                                && ((ancestor.value().classes().any(|c| c == "post-caption")
                                    || ancestor.attr("id") == Some("breadcrumb-div")
                                        && editor(first).is_some())
                                    || ancestor
                                        .value()
                                        .classes()
                                        .any(|name| STORY_LAYOUT.is_match(name)))
                    })
                });
            // An article can use a single paragraph with hard line breaks.
            let multiline = site
                && element(first.id).is_some_and(|p| {
                    let Some(parent) = p.parent().and_then(ElementRef::wrap) else {
                        return false;
                    };
                    if named(parent, "entry-content")
                        && p.child_elements().any(|c| c.value().name() == "br")
                    {
                        // Count substantive lines as paragraphs even in short, dense scripts.
                        return text_with_breaks(p)
                            .lines()
                            .filter(|line| {
                                line.trim().chars().nth(29).is_some()
                                    && line.contains(SENTENCE_ENDS)
                            })
                            .nth(1)
                            .is_some();
                    }
                    named(parent, "text-box")
                        && first.text.chars().nth(599).is_some()
                        && p.child_elements()
                            .filter(|c| c.value().name() == "br")
                            .nth(3)
                            .is_some()
                });
            // A single long paragraph needs a headline and article metadata.
            let substantial_story = article_page
                && first.article.is_some()
                && first.text.chars().nth(599).is_some()
                && first.text.matches(SENTENCE_ENDS).nth(3).is_some();
            multiline
                || layout
                    && (substantial_story
                        || prose.any(|p| {
                            p.text != first.text
                                && p.article == first.article
                                && p.body == first.body
                                && editor(p) == editor(first)
                        }))
        }) {
            return String::new();
        }
    }
    // Treat an explicit story region as a boundary, even when it has siblings
    // with enough prose to qualify as an introductory paragraph.
    let container = first_passage
        .groups
        .iter()
        .skip_while(|group| **group != id)
        .nth(1)
        .copied()
        .filter(|parent| {
            element(id).is_some_and(|e| !matches!(e.value().name(), "article" | "main"))
                && element(*parent).is_some_and(|e| e.value().name() != "body")
        });
    let parent = container.filter(|_| element(id).is_some_and(|e| !story_region(e, false)));
    let last_passage = &passages[last];
    let first_block = element(first_passage.id);
    if let Some(text) = first_block.and_then(illustrated_report) {
        return text;
    }
    // Some stories are split across many columns. Require an exact match
    // to the visible heading, the opening prose and a winning paragraph.
    // Metadata never supplies new text, only corroborates visible passages.
    let opening = heading.filter(|_| first >= 2).and_then(|title| {
        let eligible = |p: &&Passage| {
            p.article == article
                && p.score > 0
                && p.paragraph
                && p.text.chars().nth(59).is_some()
                && element(p.id).is_some_and(|e| e.value().name() == "p")
        };
        let earlier = &passages[first.saturating_sub(80)..first];
        earlier.iter().filter(eligible).nth(1)?;
        let body = normalize(&embedded::structured_body(doc, title)?);
        let mut rest = body.as_str();
        let mut ids = HashSet::new();
        for p in earlier.iter().filter(eligible) {
            let text = normalize(&p.text);
            if ids.is_empty() && !rest.starts_with(&text) {
                continue;
            }
            if let Some((_, after)) = rest.split_once(&text) {
                ids.insert(p.id);
                rest = after;
            }
        }
        (ids.len() >= 2
            && passages[first..=last]
                .iter()
                .filter(eligible)
                .take(8)
                .any(|p| rest.contains(&normalize(&p.text))))
        .then_some(ids)
    });
    let opening = opening.or_else(|| {
        if first < 2 {
            return None;
        }
        competing_panels::schedule_intro(&passages[..first], element(id)?, article?, layout)
    });
    // A listing may split price ranges and model questions across
    // separate blocks. Keep the other block but skip individual cards.
    let listing = element(id).filter(|_| article.is_none() && body.is_none());
    let price_list = |e: ElementRef| {
        e.child_elements().any(|t| {
            t.value().name() == "table"
                && t.child_elements().any(|c| c.value().name() == "thead")
                && t.text().any(|s| s.contains(['₹', '$', '€', '£', '¥']))
        }) && e.child_elements().any(|h| h.value().name() == "h2")
    };
    let questions = |e: ElementRef| {
        e.child_elements().any(|h| h.value().name() == "h2")
            && e.child_elements()
                .filter(|d| {
                    d.child_elements().any(|h| {
                        h.value().name() == "h3" && h.text().any(|t| t.trim_end().ends_with('?'))
                    })
                })
                .nth(1)
                .is_some()
    };
    let paired = listing.and_then(|e| {
        let prices = price_list(e);
        if !prices && !questions(e) {
            return None;
        }
        let main = e
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|a| a.value().name() == "main")?;
        // Both blocks must be unique. Do not guess which product a
        // question belongs to when multiple tables share the page.
        let mut blocks = main
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|n| price_list(*n) || questions(*n));
        let one = blocks.next()?;
        let two = blocks.next()?;
        if blocks.next().is_some() {
            return None;
        }
        let other = if one == e { two } else { one };
        (if prices {
            questions(other)
        } else {
            price_list(other)
        })
        .then_some(other.id())
    });
    let quote_section = listing
        .filter(|e| {
            e.child_elements().any(|u| u.value().name() == "ul")
                && passages[first..=last]
                    .iter()
                    .filter(|p| {
                        p.text.bytes().any(|b| b.is_ascii_digit())
                            && p.groups.contains(&id)
                            && element(p.id).is_some_and(|e| e.value().name() == "li")
                    })
                    .nth(5)
                    .is_some()
        })
        .and_then(|e| {
            e.ancestors()
                .filter_map(ElementRef::wrap)
                .find(|a| a.value().name() == "section")
        });
    // Dense tables can win over a dashboard's opening quote. Require a
    // numeric summary matching the heading in the same main region.
    let dashboard = (article.is_none() && body.is_none() && first > 0)
        .then(|| {
            let winner = element(id)?;
            let main = winner
                .ancestors()
                .filter_map(ElementRef::wrap)
                .find(|e| e.value().name() == "main")?;
            let lead = passages[..first].iter().position(|p| {
                p.score > 0
                    && p.article.is_none()
                    && p.body.is_none()
                    && p.sentence
                    && p.unlinked
                    && p.text.bytes().any(|b| b.is_ascii_digit())
                    && element(p.id).is_some_and(|e| {
                        e.value().name() == "p" && e.ancestors().any(|a| a.id() == main.id())
                    })
            })?;
            let heading = main
                .descendants()
                .filter_map(ElementRef::wrap)
                .find(|e| e.value().name() == "h1")?
                .text()
                .collect::<String>();
            if heading
                .split_whitespace()
                .zip(passages[lead].text.split_whitespace())
                .take_while(|(a, b)| a.eq_ignore_ascii_case(b))
                .count()
                < 2
                || !winner
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|e| e.value().name() == "table")
            {
                return None;
            }
            Some((
                lead,
                main.id(),
                winner.value().name() == "section"
                    && main
                        .descendants()
                        .filter_map(ElementRef::wrap)
                        .take_while(|e| e.id() != winner.id())
                        .any(|e| e.value().name() == "dl"),
            ))
        })
        .flatten();
    // Responsive layouts can repeat an identical introduction on both sides of an image.
    let repeated_intro = body
        .and_then(element)
        .filter(|e| e.attr("id") == Some("promo"))
        .and_then(|marker| {
            let parent = marker.parent()?;
            let mut leads = passages[..first].iter().enumerate().rev().filter(|(_, p)| {
                p.paragraph
                    && p.unlinked
                    && p.score > 0
                    && element(p.id).is_some_and(|e| e.parent() == Some(parent))
            });
            let (i, lead) = leads.next()?;
            leads.any(|(_, p)| p.text == lead.text).then_some(i)
        });
    // A full-page cover can precede the story section. Require a visible
    // passage matching the description, never inject metadata as text.
    let card_lead = element(id)
        .filter(|e| e.value().name() == "article" && named(*e, "article-body"))
        .and_then(|e| e.parent())
        .and_then(ElementRef::wrap)
        .filter(|e| named(*e, "article-card"))
        .and_then(|card| {
            passages[..first].iter().rposition(|p| {
                p.paragraph
                    && element(p.id).is_some_and(|e| {
                        named(e, "lead3") && e.parent().is_some_and(|n| n.id() == card.id())
                    })
            })
        });
    // Gallery leads can sit outside the slide containers. Match a visible
    // heading, allowing publishers to abbreviate the social description.
    let gallery_lead = first_block.and_then(|block| {
        block
            .ancestors()
            .take(4)
            .filter_map(ElementRef::wrap)
            .find(|e| gallery_item(*e))?;
        let description = open_graph(doc.root_element(), "og:description")?.trim();
        let prefix = description.strip_suffix("...").unwrap_or(description);
        if prefix.chars().count() < 60 || first_passage.text.starts_with(prefix) {
            return None;
        }
        passages[..first].iter().rposition(|p| {
            p.unlinked
                && (p.text == description || prefix != description && p.text.starts_with(prefix))
                && element(p.id).is_some_and(|e| {
                    e.value().name() == "h2"
                        || e.parent()
                            .and_then(ElementRef::wrap)
                            .is_some_and(|parent| parent.value().name() == "h2")
                })
        })
    });
    let cover_lead = first_block.and_then(|block| {
        let section = block
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|e| matches!(e.attr("id"), Some("postArticle" | "TRT-ARTICLE-BODY-ID")))?;
        let cover = section.prev_siblings().find_map(ElementRef::wrap);
        let description = open_graph(doc.root_element(), "og:description")?.trim();
        if first_passage.text.starts_with(description) {
            return None;
        }
        passages[..first].iter().rposition(|p| {
            p.unlinked
                && p.text == description
                && element(p.id).is_some_and(|e| {
                    if section.attr("id") == Some("TRT-ARTICLE-BODY-ID") {
                        return e.value().name() == "div"
                            && named(e, "font-body")
                            && named(e, "font-light");
                    }
                    let Some(cover) = cover else {
                        return false;
                    };
                    e.value().name() == "p"
                        && e.ancestors().filter_map(ElementRef::wrap).any(|a| {
                            named(a, "cover-wrapper")
                                && (a == cover || a.parent().is_some_and(|n| n.id() == cover.id()))
                        })
                })
        })
    });
    let opening_parent = first_block.and_then(|e| e.parent()).map(|n| n.id());
    let article = first_block.and_then(|e| {
        e.ancestors()
            .filter_map(ElementRef::wrap)
            .find(|e| e.value().name() == "article")
    });
    // A table header may be the last passage with enough words to score.
    // Keep the remaining cells in that same table, never its siblings.
    let table = |p: &Passage| {
        let cell = element(p.id)?.parent().and_then(ElementRef::wrap)?;
        if !matches!(cell.value().name(), "td" | "th") {
            return None;
        }
        cell.ancestors()
            .take(3)
            .filter_map(ElementRef::wrap)
            .find(|node| node.value().name() == "table")
            .map(|node| node.id())
    };
    let closing_table = table(last_passage);
    // A report can end with the figures. Only extend through uninterrupted
    // siblings of the last selected block, never past an intervening widget.
    let mut closing_row = last_passage.id;
    let mut row_end = last;
    for (i, row) in passages.iter().enumerate().skip(last + 1) {
        if !row.unlinked
            || row.score != 0
            || row.text.chars().nth(39).is_some()
            || !element(closing_row)
                .and_then(next_element)
                .is_some_and(|e| e.id() == row.id && article_row(e))
        {
            break;
        }
        closing_row = row.id;
        row_end = i;
    }
    // A rule implicitly closes the bold subject paragraph before a list.
    // Keep the two introductory paragraphs only for a labeled list.
    let list_intro = first_block.is_some_and(|item| {
        if first < 2 || item.value().name() != "li" {
            return false;
        }
        let lead = &passages[first - 2];
        let subject = &passages[first - 1];
        let Some(label) = element(subject.id) else {
            return false;
        };
        lead.unlinked
            && subject.unlinked
            && lead.text.ends_with([':', '：'])
            && subject.text.contains([':', '：'])
            && element(lead.id)
                .is_some_and(|p| p.value().name() == "p" && next_element(p) == Some(label))
            && label.value().name() == "p"
            && label
                .child_elements()
                .any(|c| matches!(c.value().name(), "b" | "strong"))
            && next_element(label)
                .filter(|e| e.value().name() == "hr")
                .and_then(next_element)
                .is_some_and(|list| list.child_elements().next() == Some(item))
    });
    // A linked description is already selected by marked_supplement.
    // Keep intervening dates when scoring starts inside or just after
    // their list. Each row must be an existing visible passage in the winner.
    let list_start = first_block.and_then(|block| {
        if first < 3 || !first_passage.unlinked {
            return None;
        }
        let end = match block.value().name() {
            "li" => first,
            "p" if first_passage.sentence => first - 1,
            _ => return None,
        };
        let item = element(passages[end].id)?;
        let list = item.parent().and_then(ElementRef::wrap)?;
        if !matches!(list.value().name(), "ul" | "ol")
            || end < first && (next_element(item).is_some() || next_element(list) != Some(block))
        {
            return None;
        }
        let label = list.prev_siblings().find_map(ElementRef::wrap)?;
        if !matches!(label.value().name(), "h2" | "h3") || !opening_heading(label) {
            return None;
        }
        let mut earlier = passages[..=end].iter().enumerate().rev();
        let mut region = vec![list, block];
        region.extend(label.descendent_elements());
        for row in std::iter::once(item).chain(item.prev_siblings().filter_map(ElementRef::wrap)) {
            let (_, line) = earlier.next()?;
            if row.id() != line.id
                || !belongs(line)
                || !line.unlinked
                || row.value().name() != "li"
                || row.value().attrs().next().is_some()
                || row.child_elements().next().is_some()
                || !line.text.contains(char::is_numeric)
            {
                return None;
            }
            region.push(row);
        }
        let (start, title) = earlier.next()?;
        let (_, intro) = earlier.next()?;
        let lead = element(intro.id)?;
        region.push(lead);
        if end - start < 2
            || title.id != label.id()
            || !belongs(title)
            || !title.unlinked
            || !belongs(intro)
            || !intro.sentence
            || lead.value().name() != "p"
            || lead.parent() != list.parent()
            || !has_itemprop(lead, "description")
            || !marked_supplement(lead, id, container, true, intro)
            || !visible_rows(list, region, layout)
        {
            return None;
        }
        // An unrelated recommendation can be premium. Only an exact
        // article record can resolve that ambiguity about a visible lead.
        let allowed = match embedded::matching_report(doc, heading.unwrap_or_default(), layout.url)
        {
            embedded::ArticleRecord::Conflict => false,
            embedded::ArticleRecord::Single(Some(body)) if body.contains(&intro.text) => {
                layout.permits_reported_list()
            }
            _ => layout.permits_recovery(),
        };
        allowed.then_some(start)
    });
    // A wrapped price table may end with a unit ratio and its source.
    let price_unit = passages.get(last + 1).and_then(|note| {
        if !note.unlinked
            || !["单位：", "單位：", "Unit:", "Units:"]
                .iter()
                .any(|prefix| note.text.starts_with(prefix))
        {
            return None;
        }
        let wrapper = element(last_passage.id)?;
        wrapper
            .child_elements()
            .next()
            .filter(|c| c.value().name() == "table")?;
        next_element(wrapper).filter(|p| p.id() == note.id && p.value().name() == "p")
    });
    let price_source = price_unit
        .and_then(next_element)
        .filter(|p| p.value().name() == "p")
        .map(|p| p.id());
    let last_id = last_passage.id;
    let closing_parent = last_passage.groups.get(1).copied();
    let last_sentence = last_passage.sentence;
    // A story may open with a text wrapper before its embedded media frames.
    let lead_frame = article
        .filter(|a| a.value().name() == "article")
        .filter(|_| {
            element(id).is_some_and(|e| {
                std::iter::once(e)
                    .chain(e.ancestors().take(4).filter_map(ElementRef::wrap))
                    .any(|a| named(a, "frame-type-text"))
            })
        })
        .and_then(|a| {
            a.child_elements().find(|e| {
                named(*e, "news-text-wrap")
                    && e.child_elements()
                        .filter(|v| v.value().name() == "p")
                        .nth(1)
                        .is_some()
            })
        })
        .map(|e| e.id());
    let story_article = first_passage.article;
    // Separate editor blocks can win scoring independently. Reunite only
    // paragraphs in the same explicitly free region and published body.
    let free_blocks = first_block
        .and_then(|e| {
            e.ancestors()
                .filter_map(ElementRef::wrap)
                .take(6)
                .find(|a| named(*a, "no-paywall"))
        })
        .and_then(|region| declared_free_region(region).map(|text| (region.id(), text)));
    // An event summary can be the only readable copy of a result when
    // malformed attributes swallow a row in a later results table.
    let event_summary = container.and_then(element).and_then(|wrapper| {
        let lead = wrapper.child_elements().next()?;
        (lead.value().name() == "p"
            && lead.child_elements().next()?.value().name() == "strong"
            && wrapper
                .child_elements()
                .take_while(|e| e.id() != id)
                .any(|e| e.value().name() == "table" && named(e, "vevent")))
        .then_some(lead.id())
    });
    // Some editors wrap each opening paragraph in a plain div. Scripts
    // without spaces or terminal punctuation have no usable stopword ratio.
    let opening_blocks = story_article.and_then(|story| {
        let wrapper = element(id)?.parent().and_then(ElementRef::wrap)?;
        if !named(wrapper, "entry-content") {
            return None;
        }
        let pair = passages.get(first.checked_sub(2)?..first)?;
        pair.iter()
            .all(|p| {
                p.article == Some(story)
                    && p.body == body
                    && p.unlinked
                    && p.score > 0
                    && p.text.chars().nth(149).is_some()
                    && element(p.id).is_some_and(|e| {
                        e.value().name() == "div"
                            && e.attr("class").is_none()
                            && e.parent().is_some_and(|parent| parent.id() == wrapper.id())
                    })
            })
            .then_some(first - 2)
    });
    let closing_group = last_passage.groups.first().copied();
    // Excerpts are sometimes just a shortened copy of the first paragraph.
    let excerpt = story_article.and_then(|story| {
        passages[..=first]
            .iter()
            .rposition(|p| {
                p.article == Some(story)
                    && p.unlinked
                    && element(p.id).is_some_and(|e| {
                        e.value().classes().any(|c| c.ends_with("__excerpt"))
                            && e.parent()
                                .and_then(ElementRef::wrap)
                                .is_some_and(|h| h.value().name() == "header")
                    })
            })
            .map(|i| {
                let prefix = passages[i].text.trim_end_matches(['…', '.']).trim_end();
                (
                    i,
                    passages[first..=last]
                        .iter()
                        .skip(usize::from(i == first))
                        .take(8)
                        .filter(|p| p.article == Some(story))
                        .map(|p| p.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                        .contains(prefix),
                )
            })
    });
    let tail_class = element(last_id)
        .filter(|e| e.value().name() == "p")
        .and_then(|e| e.attr("class"))
        .filter(|s| !s.is_empty());
    let description = std::cell::LazyCell::new(|| {
        open_graph(doc.root_element(), "og:description").map(normalize)
    });
    // Time-stamped rows following a timezone heading may lack sentence punctuation.
    let calendar_end = passages
        .get(last + 1)
        .filter(|p| {
            p.unlinked && belongs(p) && (p.text.ends_with("(GMT)") || p.text.ends_with("(UTC)"))
        })
        .and_then(|_| {
            let rows = passages
                .iter()
                .skip(last + 2)
                .take_while(|p| {
                    p.unlinked
                        && belongs(p)
                        && p.text.split_once(' ').is_some_and(|(time, event)| {
                            time.len() == 4
                                && time.bytes().all(|c| c.is_ascii_digit())
                                && event.contains(' ')
                        })
                })
                .count();
            (rows >= 2).then_some(last + 1 + rows)
        });
    // An opening quotation may carry no score in the fallback language.
    let attribution = first_passage.text.starts_with("– ") || first_passage.text.starts_with("— ");
    // The visible description may start an entire sibling column separated
    // from the winning column by a photo or an empty advertising slot.
    let sibling_start = first.checked_sub(1).and_then(|last| {
        let passage = &passages[last];
        let node = element(passage.id)?;
        let wrapper = if passage.paragraph {
            node.parent().and_then(ElementRef::wrap)?
        } else {
            node
        };
        if passage.unlinked
            && passage.sentence
            && passage.score > 0
            && passage.text.chars().nth(59).is_some()
            && description.as_deref() == Some(passage.text.as_str())
            && layout
                .summary_before(passage, node, element(id)?, &passages[first..])
                .is_some()
        {
            return Some(last);
        }
        // The stopword average cannot confirm an unspaced opening.
        if count == 0
            && named(wrapper, "lead")
            && layout_recovery::adjacent_lead(wrapper, passage, &passages[first..], id).is_some()
            && layout.permits_recovery()
        {
            return Some(last);
        }
        if story_article.is_none()
            || wrapper.value().name() != "div"
            || wrapper.parent()?.id() != container?
            || !(named(wrapper, "lead")
                || passage.paragraph && (wrapper.attr("class").is_none() || named(wrapper, "desc")))
        {
            return None;
        }
        let prefix = description.as_deref()?;
        if prefix.chars().nth(59).is_none() || first_passage.text.starts_with(prefix) {
            return None;
        }
        passages[..first]
            .iter()
            .enumerate()
            .rev()
            .take_while(|(_, p)| {
                p.article == story_article
                    && p.unlinked
                    && (p.id == wrapper.id()
                        || p.paragraph && p.groups.first() == Some(&wrapper.id()))
            })
            .find(|(_, p)| p.text == prefix)
            .map(|(i, _)| i)
    });
    // A Markdown editor can split the body into sibling blocks at a
    // subheading. Require the same paragraph marker on both sides.
    let editor_body = element(id).and_then(|section| {
        let wrapper = section.parent().and_then(ElementRef::wrap)?;
        if !named(wrapper, "bodyContent")
            || !section
                .child_elements()
                .any(|e| named(e, "md-block-paragraph"))
        {
            return None;
        }
        Some(wrapper.id())
    });
    // A heading and its first subheading may separate the summary from the prose.
    let header_summary = element(id)
        .filter(|b| named(*b, "article-body"))
        .and_then(|b| {
            let summary = b.prev_siblings().find_map(ElementRef::wrap)?;
            if !named(summary, "article-header-summary") {
                return None;
            }
            passages[..first]
                .iter()
                .enumerate()
                .rev()
                .take(3)
                .find(|(_, p)| {
                    p.unlinked
                        && p.paragraph
                        && p.score > 0
                        && p.groups.first() == Some(&summary.id())
                })
                .map(|(i, _)| i)
        });
    let described_lead = passages[..first].iter().enumerate().rposition(|(i, p)| {
        // A separate text module under the headline can precede the
        // post content, with a photo and byline in between.
        if p.unlinked
            && p.paragraph
            && p.text.chars().nth(79).is_some()
            && first_passage
                .groups
                .first()
                .copied()
                .and_then(element)
                .is_some_and(|post| {
                    named(post, "et_pb_post_content")
                        && post
                            .prev_siblings()
                            .filter_map(ElementRef::wrap)
                            .find(|c| named(*c, "et_pb_text"))
                            .is_some_and(|lead| {
                                p.groups.contains(&lead.id())
                                    && lead.child_elements().any(|inner| {
                                        named(inner, "et_pb_text_inner")
                                            && inner.child_elements().count() == 1
                                    })
                            })
                })
        {
            return true;
        }
        // Some publishers wrap the lead and the body in adjacent columns.
        // Require both the visible deck and the selected story to agree.
        if p.unlinked
            && p.paragraph
            && p.article == first_passage.article
            && p.text.len() >= 50
            && !first_passage.text.starts_with(&p.text)
            && element(p.id).is_some_and(|e| {
                (e.value().classes().any(|c| c.ends_with("--lead"))
                    || e.parent()
                        .and_then(ElementRef::wrap)
                        .is_some_and(|a| a.value().classes().any(|c| c.ends_with("__excerpt"))))
                    && e.ancestors().filter_map(ElementRef::wrap).take(3).any(|a| {
                        next_element(a)
                            .is_some_and(|body| first_passage.groups.first() == Some(&body.id()))
                    })
            })
            && description.as_deref() == Some(p.text.as_str())
        {
            return true;
        }
        // A short, punctuation-free deck may have no score at all.
        if i + 1 == first
            && p.unlinked
            && p.paragraph
            && belongs(p)
            && element(p.id)
                .is_some_and(|e| e.value().name() == "p" && next_element(e) == first_block)
            && !first_passage.text.starts_with(&p.text)
            && description.as_deref() == Some(p.text.as_str())
        {
            return true;
        }
        // Standalone inline text is recorded against its parent. Require the
        // full social description for this unlabelled sibling of the body.
        let inline = !p.paragraph && Some(p.id) == parent && i + 1 == first;
        p.unlinked
            && p.score > 0
            && (inline
                || p.paragraph
                    && p.groups
                        .first()
                        .copied()
                        .and_then(element)
                        .is_some_and(|e| named(e, "description")))
            && description.as_deref().is_some_and(|prefix| {
                prefix.chars().nth(59).is_some()
                    && p.text.starts_with(prefix)
                    && (!inline || p.text == prefix)
                    && !first_passage.text.starts_with(prefix)
            })
    });
    let mut comparison = (None, None);
    let mut first_output = true;
    let mut emitted_chart = None;
    let mut responsive_lead = None;
    let first_id = passages[first].id;
    inline::join_passages(passages.into_iter().enumerate().filter_map(|(i, p)| {
        // A long statistic can qualify as a passage in its own right.
        // Skip only rows whose own panel has already been emitted.
        if emitted_chart.is_some_and(|panel| p.groups.contains(&panel))
            || excerpt == Some((i, true)) {
            return None;
        }
        let between = i > first && i < last;
        if between && p.score > 0 && story_article.is_some()
            && p.article == story_article && p.groups.get(3) == Some(&id)
        {
            if let Some((summary, label)) = element(p.id).and_then(comparison_column) {
                let mut text = String::new();
                for (node, last) in [(summary, &mut comparison.0), (label, &mut comparison.1)] {
                    if last.replace(node.id()) != Some(node.id()) {
                        text.push_str(&visible_heading(node, &HashSet::new()));
                        text.push_str("\n\n");
                    }
                }
                text.push_str(&p.text);
                return Some((text, p.prose_group));
            }
        }
        if i < first && p.paragraph && p.unlinked && p.score > 0
            && story_article.is_some() && p.article == story_article
        {
            if let Some(refs) = element(p.id).and_then(statutory_references) {
                return Some((format!("{}\n\n{refs}", p.text), p.prose_group));
            }
        }
        let table_tail =
            i > last && p.unlinked && closing_table.is_some() && table(&p) == closing_table;
        // first and last are the outermost scoring passages in the winning
        // group. Outside them only a closing table can qualify by membership.
        let selected = i == first || i == last || (between || table_tail) && belongs(&p);
        let same_story = p.article == story_article && p.body == body;
        let gap = between && same_story && !selected;
        // Wrappers inside list items can push the story beyond scoring depth.
        // Limit recovery to unlinked prose between confirmed story paragraphs.
        let list_prose = gap
            && p.unlinked
            && p.score > 0
            && p.sentence
            && ((p.article.is_some()
                && p.groups.get(3) == Some(&id)
                && p.text.chars().nth(39).is_some()
                && element(p.id).is_some_and(|e| e.value().name() == "li"))
                || p.groups
                    .iter()
                    .copied()
                    .filter_map(element)
                    .find(|item| item.value().name() == "li")
                    .and_then(|item| item.parent().and_then(ElementRef::wrap))
                    .filter(|list| matches!(list.value().name(), "ul" | "ol"))
                    .is_some_and(|list| list.parent().is_some_and(|parent| parent.id() == id)));
        // Layout divs may push article details beyond the scoring window.
        // Recover only paragraphs between body passages with no intervening
        // sidebar, card or nested article.
        let nested_detail = gap
            && p.unlinked
            && p.paragraph
            && story_article.is_some()
            && p.groups.len() == 4
            && element(p.id).is_some_and(|e| {
                if e.value().name() != "p" {
                    return false;
                }
                let mut detail = false;
                // Pasted editorial text sometimes has a deep chain of layout
                // wrappers. Require one paragraph bounded by story blocks.
                let mut single = p.sentence && p.text.chars().nth(99).is_some();
                for a in e.ancestors().take(9).filter_map(ElementRef::wrap) {
                    if a.id() == id {
                        return detail;
                    }
                    if single {
                        single = a.value().name()=="div" && a.child_elements().nth(1).is_none();
                        if single && a.parent().is_some_and(|n| n.id()==id)
                            && a.prev_siblings().find_map(ElementRef::wrap).is_some_and(|v|v.value().name()=="p")
                            && next_element(a).is_some_and(|v|heading_tag(v.value().name())) {
                            return true;
                        }
                    }
                    match a.value().name() {
                        "li" => {
                            detail = a
                                .parent()
                                .and_then(ElementRef::wrap)
                                .is_some_and(|list| matches!(list.value().name(), "ol" | "ul"))
                        }
                        "ul" | "ol" => {}
                        "div" => {
                            if a.prev_siblings()
                                .find_map(ElementRef::wrap)
                                .is_some_and(|f| f.value().name() == "figure")
                            {
                                // Profiles start with a short name and role, unlike
                                // a linked promotional paragraph beside a photo.
                                detail = e
                                    .parent()
                                    .and_then(ElementRef::wrap)
                                    .and_then(|w| w.child_elements().next())
                                    .is_some_and(|lead| {
                                        // A solitary short label above an ad slot
                                        // is not a name followed by a profile.
                                        lead.value().name() == "p"
                                            && next_element(lead)
                                                .is_some_and(|n| n.value().name() == "p")
                                            && lead.text().flat_map(str::chars).take(40).count()
                                                < 40
                                    });
                            }
                        }
                        _ => return false,
                    }
                }
                false
            });
        // Vacancies can end in a short, heavily linked application line
        // outside the job requirements container.
        let application = i == last + 2
            && !p.unlinked
            && p.text.ends_with("to apply")
            && element(p.id).is_some_and(|e| {
                e.prev_siblings()
                    .find_map(ElementRef::wrap)
                    .is_some_and(|h| heading_tag(h.value().name()))
                    && e.parent().and_then(ElementRef::wrap).is_some_and(|node| {
                        named(node, "job-description")
                            && element(id).is_some_and(|winner| {
                                winner.ancestors().any(|a| a.id() == node.id())
                            })
                    })
            });
        let opening_quote = i + 1 == first
            && attribution
            && p.unlinked
            && p.groups.get(1) == Some(&id)
            && p.groups.first().copied().and_then(element).is_some_and(|e| {
                e.value().name() == "blockquote" && !is_status(e)
                    && (named(e, "wp-block-quote") || p.text.starts_with(['„', '“', '«'])
                        && p.text.ends_with(['”', '“', '»']))
            });
        let nested_quote = gap && p.paragraph && story_article.is_some()
            && p.groups.first() != Some(&id)
            && element(p.id).is_some_and(|e| editorial_quote(e, id));
        let quote = gap
            && p.score > 0
            && p.text.starts_with('“')
            && p.text.contains('”')
            && p.sentence
            && element(p.id).is_some_and(|e| e.ancestors().any(|a| a.id() == id));
        // A public preview may end mid-sentence in a second text block.
        // Require consecutive, equally marked prose with no intervening card.
        let preview_tail = i == last + 1
            && last_sentence
            && p.unlinked
            && p.score > 0
            && same_story
            && (p.text.ends_with("...") || p.text.ends_with('…'))
            && p.text.chars().nth(39).is_some()
            && p.text.contains(['。', '!', '！', '?', '？', '.'])
            && element(last_id).zip(element(p.id)).is_some_and(|(a, b)| {
                a.value().name() == "div"
                    && b.value().name() == "div"
                    && a.attr("class")
                        .is_some_and(|v| !v.trim().is_empty() && Some(v) == b.attr("class"))
                    && next_element(a) == Some(b)
            });
        // An official quote may be a single decimal in a list under the last heading.
        let rate = i == last + 1 && p.unlinked
            && p.text.split_once(['.', ',']).is_some_and(|(whole, fraction)| {
                !whole.is_empty() && (1..=6).contains(&fraction.len())
                    && whole.bytes().chain(fraction.bytes()).all(|c| c.is_ascii_digit())
            })
            && element(last_id).filter(|h| heading_tag(h.value().name()))
                .and_then(next_element).is_some_and(|list| {
                    list.value().name() == "ul" && list.child_elements().count() == 1
                        && list.child_elements().next().is_some_and(|li| li.id() == p.id)
                });
        // Keep contact links only beside a phone number in the same directory.
        if !p.unlinked && p.score == 0 && directory_url(&p.text)
            && !element(p.id).and_then(next_element).is_some_and(|next| {
                next.value().name() == "p"
                    && next.text().flat_map(str::bytes).filter(u8::is_ascii_digit).take(7).count() == 7
            })
        {
            return None;
        }
        let detail_tail = i == last + 1
            && p.unlinked
            && (p.id == last_id && p.text.starts_with("($")
                || !last_sentence
                    && p.sentence
                    && !p.paragraph
                    && p.groups.get(1).copied() == closing_parent
                    && p.text.starts_with(char::is_lowercase));
        // A row group pushes dated price rows one level beyond the
        // scoring depth. Keep them only between selected story passages.
        let dated_row = gap
            && p.unlinked
            && p.text.contains(['₹', '$', '£', '€', '¥'])
            && p.groups.get(4) == Some(&id)
            && element(p.id).is_some_and(|e| {
                e.attr("role") == Some("row")
                    && e.descendants()
                        .filter_map(ElementRef::wrap)
                        .any(|c| c.value().name() == "time" && c.attr("datetime").is_some())
            })
            && p.groups
                .get(2)
                .copied()
                .and_then(element)
                .is_some_and(|e| e.attr("role") == Some("table"));
        // A bare text run terminated by <br> belongs to the winning element itself.
        let embedded_fact = gap
            && p.unlinked
            && p.score > 0
            && (p.id == id && p.sentence
                || p.groups.get(4) == Some(&id)
                    && p.text.chars().nth(59).is_some()
                    && p.groups
                        .get(1)
                        .copied()
                        .and_then(element)
                        .is_some_and(|e| e.value().name() == "blockquote"));
        let compact_tail = i > last
            && i <= last + 4
            && p.paragraph
            && p.unlinked
            && p.article == story_article
            && p.groups.first() == closing_group.as_ref()
            && tail_class.is_some()
            && element(p.id)
                .is_some_and(|e| e.value().name() == "p" && e.attr("class") == tail_class)
            && (2..=5).contains(&p.text.chars().count())
            && p.text.chars().all(|c| matches!(c, '一'..='鿿'));
        let status = between && !selected && story_article.is_some()
            && p.article == story_article && element(p.id).is_some_and(|e| embedded_status(e, id));
        let adjacent_photo = i + 1 == first && p.unlinked && p.article == story_article
            && element(p.id).is_some_and(|e| adjacent_caption(e, &p.text, id));
        let lead_photo = i < first && p.unlinked && p.score > 0 && story_article.is_some()
            && p.article == story_article && element(p.id).is_some_and(|e| header_photo(e, &p.text));
        // Schema.org answers often sit below the scoring depth. Restrict
        // recovery to FAQs directly inside the selected story.
        let faq_answer = !selected && p.paragraph && p.score > 0 && p.unlinked
            && p.groups.get(1).copied().and_then(element)
                .filter(|a| has_itemprop(*a, "acceptedAnswer"))
                .is_some_and(|a| a.ancestors().filter_map(ElementRef::wrap).nth(1)
                    .is_some_and(|f| f.attr("itemtype") == Some("https://schema.org/FAQPage")
                        && f.parent().is_some_and(|n| n.id() == id)));
        // Imported event tables can precede the winning wrapper. Numbered
        // MediaWiki subsections can also nest beyond its scoring depth.
        let results = !selected && same_story && story_article.is_some()
            && (i < first && p.unlinked && event_summary == Some(p.id) && p.text.chars().nth(79).is_some()
            || i < first && p.unlinked && p.groups.iter().take(2).copied().filter_map(element).any(|t| {
                t.value().name() == "table" && named(t, "vevent")
                    && t.parent() == element(id).and_then(|e| e.parent())
            }) || p.groups.iter().take(3).copied().filter_map(element).any(|s| {
                s.value().name() == "section" && s.attr("data-mw-section-id").is_some()
                    && s.ancestors().take(10).any(|a| a.id() == id)
                    && (p.id == s.id() && (p.unlinked || p.score > 0)
                        || p.unlinked && (element(p.id).is_some_and(|e| heading_tag(e.value().name()))
                            || i < last && p.groups.first().copied().and_then(element)
                                .is_some_and(|e| named(e, "mw-heading"))))
            }));
        // WordPress FAQ and labelled fact blocks can nest beyond the
        // scoring depth. Keep only unlinked text within the winning column.
        let inset = gap && p.unlinked && p.score > 0
            && story_article.is_some() && p.groups.len() == 4
            && element(p.id).is_some_and(|e| {
                let label = e.value().name() == "p" && named(e, "wp-block-paragraph")
                    && e.child_elements().next().is_some_and(|c| c.value().name() == "strong"
                        && next_element(c).is_some_and(|br| br.value().name() == "br"));
                let faq = named(e, "rank-math-question")
                    || e.parent().and_then(ElementRef::wrap).is_some_and(|a| named(a, "rank-math-answer"));
                (label || faq) && e.ancestors().take(5).filter_map(ElementRef::wrap).any(|a|
                    a.parent().is_some_and(|v| v.id() == id)
                    && (label && a.value().name() == "section" || faq && named(a, "rank-math-faq")))
            });
        // A heavily linked lede may have no score. Require multiple sources,
        // intervening prose and the same paragraph style as the story.
        let linked_lead = i + 1 == first && !p.unlinked && p.paragraph
            && p.article.is_some() && same_story
            && p.text.ends_with('.') && p.text.split_whitespace().nth(19).is_some()
            && element(p.id).is_some_and(|e| {
                e.value().name() == "p" && e.attr("class").is_some()
                    && e.child_elements().filter(|a| a.value().name() == "a").nth(1).is_some()
                    && e.children().filter_map(|n| n.value().as_text())
                        .flat_map(|t| t.split_whitespace()).nth(5).is_some()
                    && next_element(e).is_some_and(|n| n.id() == first_id
                        && n.value().name() == "p" && n.attr("class") == e.attr("class"))
            });
        let in_body = selected || linked_lead || inset || faq_answer || status || lead_photo || embedded_fact
            || results
            || (row_end > last + 1 && i > last && i <= row_end)
            || compact_tail
            || quote
            || dated_row
            || detail_tail || rate
            || preview_tail
            || nested_detail
            || application
            || list_prose
            || opening_blocks.is_some_and(|start| (start..first).contains(&i));
        let calendar = i > last && calendar_end.is_some_and(|end| i <= end);
        let photo_note = !in_body && i >= first && i <= last + 1 && p.unlinked && p.groups.first() == Some(&id)
            && element(p.id).is_some_and(|e| named(e, "pictext")
                && e.prev_siblings().find_map(ElementRef::wrap)
                    .is_some_and(|v| v.child_elements().any(|c| c.value().name() == "img")));
        // A standalone bold deck can share the story column style without ending in punctuation.
        let bold_deck = i + 1 == first
            && p.paragraph
            && p.unlinked
            && p.score > 0
            && p.text.chars().nth(79).is_some()
            && element(p.id).zip(element(id)).is_some_and(|(lead, story)| {
                lead.child_elements().any(|c| c.value().name() == "strong")
                    && lead
                        .parent()
                        .and_then(ElementRef::wrap)
                        .is_some_and(|wrapper| {
                            next_element(wrapper) == Some(story)
                                && wrapper.value().classes().any(|class| {
                                    class.len() >= 8 && story.value().classes().any(|c| c == class)
                                })
                        })
            });
        // A preceding sibling needs at least 30% of the body's average stopword count.
        let is_intro = i < first
            && count > 0
            && p.sentence
            && p.stopword_hits > 2
            && p.stopword_hits * count * 10 > hits * 3
            && parent.is_some_and(|parent| match p.groups.as_slice() {
                [direct, ..] if *direct == parent => true,
                [direct, ancestor, ..] if *ancestor == parent => {
                    element(*direct).is_some_and(|e| !story_region(e, false))
                }
                // Editors can wrap one section in a second section before a chart.
                [inner, outer, root, ..] if *root == parent && p.unlinked => {
                    [*inner, *outer, id].into_iter().all(|key| {
                        element(key).is_some_and(|e| e.value().name() == "section")
                    })
                }
                _ => false,
            });
        let is_opening_label = i + 1 == first
            && element(p.id).is_some_and(|e| {
                e.parent().and_then(ElementRef::wrap).is_some_and(|parent| {
                    Some(parent.id()) == opening_parent
                        && !matches!(parent.value().name(), "body" | "header")
                }) && (matches!(p.edge_label, Some(EdgeLabel::Opening | EdgeLabel::Either))
                    || p.unlinked && opening_heading(e))
            });
        // The lead and body can occupy separate branches of the same article.
        let is_summary = !in_body
            && p.unlinked
            && story_article.is_some()
            && p.article == story_article
            && element(p.id).is_some_and(|e| {
                if i < first
                    && ((e.value().name() == "p"
                        && (named(e, "p1-intro")
                            || e.value().classes().any(|c| c.ends_with("__lead"))
                                && e.parent()
                                    .and_then(ElementRef::wrap)
                                    .is_some_and(|h| {
                                        h.value().name() == "header"
                                            || (named(h, "headline")
                                                && h.child_elements()
                                                    .any(|c| c.value().name() == "h1"))
                                    })
                            || e.parent()
                                .and_then(ElementRef::wrap)
                                .is_some_and(|parent| named(parent, "article-lead"))))
                        || named(e, "atomsArticleLead")
                        || excerpt == Some((i, false))
                        || (named(e, "excerpt")
                            && story_article
                                .and_then(element)
                                .is_some_and(|a| named(a, "singular-post"))))
                {
                    return true;
                }
                e.ancestors()
                    .filter_map(ElementRef::wrap)
                    .find(|a| a.value().name() == "ul")
                    .and_then(|ul| ul.parent().and_then(ElementRef::wrap))
                    .is_some_and(|section| {
                        section.value().name() == "section"
                            && section.attr("data-column").is_some()
                            && section.child_elements().any(|c| {
                                c.child_elements().any(|h| {
                                    h.value().name() == "h2"
                                        && h.attr("title") == Some("Das Wichtigste in Kürze")
                                })
                            })
                    })
            });
        let is_kicker = i < first
            && p.unlinked
            && article
                .is_some_and(|article| element(p.id).is_some_and(|e| headline_kicker(e, article)));
        let is_closing_label = i == last + 1
            && p.groups.first().copied() == closing_group
            && (matches!(p.edge_label, Some(EdgeLabel::Closing | EdgeLabel::Either))
                || !p.unlinked && p.paragraph && p.score == 0
                    && element(p.id).is_some_and(|e| dated_source(e, &p.text))
                // Reporting often ends with paired case and hearing fields.
                || p.unlinked && p.text.starts_with("Hearing Date: ")
                    && p.text.bytes().filter(u8::is_ascii_digit).count() >= 5
                    && element(last_id).is_some_and(|prev|
                        next_element(prev).is_some_and(|n| n.id()==p.id)
                            && prev.text().next().is_some_and(|s| s.starts_with("Case Title: ")))
                || (p.unlinked
                    && (p.text.ends_with('…')
                        || !last_sentence && p.sentence && p.text.chars().count() < 12)
                    && p.text.chars().any(char::is_alphabetic)
                    && element(p.id).is_some_and(|e| e.value().name() == "p")));
        let dashboard_fact = dashboard.is_some_and(|(lead, main, details)| {
            i == lead
                || details
                    && i > lead
                    && i < first
                    && p.unlinked
                    && p.article.is_none()
                    && p.body.is_none()
                    && element(p.id).is_some_and(|e| {
                        e.ancestors().any(|a| a.id() == main)
                            && e.ancestors()
                                .filter_map(ElementRef::wrap)
                                .any(|a| matches!(a.value().name(), "figure" | "section"))
                    })
        });
        let paired_fact = !in_body && p.score > 0
            && p.article.is_none()
            && p.body.is_none()
            && (paired.is_some_and(|id| p.groups.contains(&id))
                || quote_section.is_some_and(|section| {
                    p.sentence
                        && p.unlinked
                        && element(p.id).is_some_and(|e| {
                            e.value().name() == "p"
                                && e.ancestors()
                                    .filter_map(ElementRef::wrap)
                                    .find(|a| has_itemprop(*a, "acceptedAnswer"))
                                    .is_some_and(|answer| {
                                        answer
                                            .ancestors()
                                            .filter_map(ElementRef::wrap)
                                            .take_while(|a| *a != section)
                                            .any(|a| {
                                                a.attr("itemtype")
                                                    == Some("https://schema.org/FAQPage")
                                            })
                                            && answer.ancestors().any(|n| n.id() == section.id())
                                    })
                        })
                }));
        // A public preview can be split between a headline deck and
        // a paragraph directly above a subscription prompt.
        let story_excerpt = !in_body
            && p.unlinked
            && element(p.id).is_some_and(|e| {
                let Some(parent) = e.parent().and_then(ElementRef::wrap) else {
                    return false;
                };
                ((i < first && named(e, "excerpt") && named(parent, "story-header"))
                    || (p.paragraph
                        && named(parent, "content")
                        && next_element(e).is_some_and(|n| {
                            n.descendants()
                                .filter_map(ElementRef::wrap)
                                .take(12)
                                .any(|d| named(d, "lock-screen-container"))
                        })))
                    && parent.parent().is_some_and(|section| {
                        element(id)
                            .is_some_and(|body| body.ancestors().any(|a| a.id() == section.id()))
                    })
            });
        // A long analysis table may outscore the preceding explanation.
        // The page description identifies its section heading.
        let explanation = i < first
            && p.unlinked
            && p.score > 0
            && p.article.is_some()
            && p.article == story_article
            && element(p.id).is_some_and(|e| {
                e.value().name() == "p"
                    && e.parent().and_then(ElementRef::wrap).is_some_and(|section| {
                        section.value().name() == "section"
                            && section.parent().map(|a| a.id()) == story_article
                    })
                    && e.prev_siblings().find_map(ElementRef::wrap).is_some_and(|h| {
                        matches!(h.value().name(), "header" | "h2")
                            && description.as_ref().is_some_and(|d| !d.is_empty() && normalize(&h.text().collect::<String>()) == *d)
                    })
            });
        // Adding siblings to the scoring region would move the introduction
        // boundary and discard earlier paragraphs containing inline links.
        let sibling_fact = !in_body && p.unlinked
            && p.paragraph
            && same_story
            && prose_parent.is_some_and(|parent| {
                p.groups.get(1) == Some(&parent.id())
                    && p.groups.first().copied().and_then(element)
                        .is_some_and(|e| e.id() != id && named(e, "prose"))
                    && element(p.id).is_some_and(|e| e.value().name() == "p")
            });
        (in_body
            || (i < first || i > last) && p.unlinked && p.score > 0
                && editor_body.is_some_and(|group| p.groups.get(1) == Some(&group))
                && same_story
                && element(p.id).is_some_and(|e| named(e, "md-block-paragraph"))
            || list_intro && (first - 2..first).contains(&i)
            || list_start.is_some_and(|start| (start..first).contains(&i))
            || price_unit.is_some() && i == last + 1
            || price_source == Some(p.id) && p.unlinked
                && ["数据来源：", "資料來源：", "Source:"].iter().any(|s| p.text.starts_with(s))
            || sibling_fact
            || nested_opening.is_some_and(|group| p.groups.first()==Some(&group))
                && p.paragraph && p.unlinked && p.text.chars().nth(29).is_some()
            || first == last && i == last + 1 && p.unlinked && p.paragraph
                && p.score > 0 && same_story
                && element(id).zip(p.groups.first().copied().and_then(element))
                    .is_some_and(|(a,b)| paired_preview(a,b))
            || free_blocks.is_some_and(|(region, text)| {
                p.article == story_article && p.paragraph && p.text.chars().nth(39).is_some()
                && p.groups.first().copied().and_then(element).is_some_and(|block|
                    block.attr("data-block-type")==Some("unstyled")
                    && block.ancestors().take(5).any(|n| n.id()==region))
                && text.contains(&p.text)
            })
            || i == last + 1 && p.score > 0 && p.article == story_article
                && element(id).is_some_and(|block| block.attr("data-block-type") == Some("unstyled")
                    && block.parent().and_then(ElementRef::wrap).is_some_and(|r| named(r, "no-paywall"))
                    && next_element(block).is_some_and(|next| next.attr("data-block-type") == Some("unstyled")
                        && p.groups.first() == Some(&next.id())))
            || i < first && p.unlinked && p.paragraph && p.score>0 && p.article==story_article
                && p.groups.first().copied().and_then(element).is_some_and(|info| named(info,"post--info")
                    && next_element(info).filter(|img|named(*img,"post--img")).and_then(next_element)
                        .is_some_and(|content|content.id()==id && named(content,"post--content")))
            || i < first && p.unlinked && header_summary.is_some_and(|lead| {
                i == lead || i > lead && p.groups.first() == Some(&id)
                    && element(p.id).is_some_and(opening_heading)
            })
            || i < first && p.unlinked && heading != Some(p.text.as_str())
                && element(p.id).is_some_and(|h| h.value().name() == "h2"
                    && has_itemprop(h, "alternativeHeadline")
                    && h.ancestors().take(4).filter_map(ElementRef::wrap)
                        .any(|a| named(a, "mc-article-header") && a.parent().is_some_and(|region|
                            story_article.and_then(element).is_some_and(|article|
                                article.ancestors().any(|n| n.id() == region.id())))))
            || opening_quote || nested_quote
            || sibling_start.is_some_and(|start| (start..first).contains(&i))
            || between && p.unlinked && p.paragraph && p.score > 0
                && p.groups.get(2).copied().and_then(element).is_some_and(|e|
                    e.attr("type") == Some("infobox") && e.parent().is_some_and(|n| n.id() == id))
            || described_lead == Some(i)
            || explanation
            // Embedded economic releases can be several levels deeper than their headings.
            || story_article.is_some() && same_story
                && element(p.id).is_some_and(|e| matches!(e.value().name(), "p" | "h3")
                    && e.ancestors().take(4).filter_map(ElementRef::wrap)
                        .any(|module| module.attr("data-module") == Some("event")
                            && module.ancestors().any(|a| a.id() == id)))
            || calendar || photo_note || adjacent_photo
            || story_excerpt
            || paired_fact
            || dashboard_fact
            || i + 1 == first && p.unlinked && p.article == story_article
                && element(p.id).zip(first_block).is_some_and(|(e, block)| column_label(e, block, &p.text))
            || is_opening_label
            || gallery_lead == Some(i)
            || cover_lead == Some(i)
            || is_summary
            || i < first
                && lead_frame.is_some()
                && p.groups.first().copied() == lead_frame
                && p.article == story_article
                && p.paragraph
                && p.score > 0
            || opening.as_ref().is_some_and(|ids| ids.contains(&p.id))
            || repeated_intro == Some(i)
            // An article summary before the winning column must also be
            // corroborated by the page description.
            || (i < first && p.unlinked && p.paragraph && p.article.is_some() && p.article == story_article
                && description.as_deref() == Some(p.text.as_str())
                && element(p.id).is_some_and(|e| named(e,"c-chapo")))
            || (i<first && p.unlinked && p.score>0 && element(p.id).is_some_and(|e|named(e,"article-flash") && e.ancestors().filter_map(ElementRef::wrap).any(|a|a.value().name()=="main")) && description.as_deref()==Some(p.text.as_str()))
            || card_lead == Some(i)
            || is_kicker
            || is_closing_label
            || is_intro
            || bold_deck
            || element(p.id).is_some_and(|e| marked_supplement(e, id, container, i < first, &p)))
        .then_some(())?;
        // Desktop and mobile decks can be separated by share controls. Compare
        // only the first two selected passages and require matching breakpoints.
        if first_output {
            first_output = false;
            if let Some(subtitle) = element(p.id)
                .filter(|e| e.value().name() == "p" && p.body.is_some())
                .and_then(release_subtitle)
                .filter(|s| !s.is_empty() && !p.text.contains(s))
            {
                return Some((format!("{subtitle}\n\n{}",p.text),p.prose_group));
            }
            if let Some(a) =
                element(p.id).filter(|e| e.attr("class").is_some_and(|s| s.contains("hidden")))
            {
                responsive_lead = Some((a, p.text.clone()));
            }
        } else if let Some((a, text)) = responsive_lead.take() {
            if text == p.text && element(p.id).is_some_and(|b| responsive_variants(a, b)) {
                return None;
            }
        }
        // A truncated preview may leave the key fact in the headline alone.
        if i == first && first == last && p.text.ends_with("...")
            && element(p.id).is_some_and(|e| e.value().name() == "section"
                && e.descendants().filter_map(ElementRef::wrap).any(|c|
                    c.value().name() == "input" && c.attr("type") == Some("password")))
        {
            if let Some(title) = heading.filter(|h| !p.text.starts_with(*h)
                && p.article.and_then(element).is_some_and(|a| {
                    a.descendants().filter_map(ElementRef::wrap).any(|v|
                        v.value().name() == "h1" && visible_heading(v, &HashSet::new()) == *h)
                }))
            {
                return Some((format!("{title}\n\n{}", p.text), p.prose_group));
            }
        }
        if i == last && p.article.is_some() && p.score > 0 {
            if let Some(facts) = element(p.id).and_then(closing_figures) {
                return Some((format!("{}\n\n{facts}", p.text), p.prose_group));
            }
        }
        if explanation {
            if let Some(labels) = element(p.id).and_then(summary_chips) {
                return Some((format!("{labels}\n\n{}", p.text), p.prose_group));
            }
        }
        if dashboard.is_some_and(|(_, _, details)| details) {
            if let Some(e) = element(p.id) {
                // Keyboard help belongs to the interactive chart, not its data.
                if dashboard_fact
                    && e.attr("id").is_some_and(|id| {
                        e.ancestors()
                            .filter_map(ElementRef::wrap)
                            .find(|a| a.value().name() == "figure")
                            .is_some_and(|figure| {
                                figure.descendants().filter_map(ElementRef::wrap).any(|n| {
                                    n.attr("aria-describedby").is_some_and(|v| {
                                        v.split_ascii_whitespace().any(|key| key == id)
                                    })
                                })
                            })
                    })
                {
                    return None;
                }
                // Dashboard labels often occupy adjacent spans. Add spaces
                // only in already extracted text, preserving filtered content.
                let mut rest = p.text.as_str();
                let mut out = String::new();
                for span in e
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .filter(|a| a.value().name() == "span" && a.child_elements().next().is_none())
                {
                    let label = normalize(&span.text().collect::<String>());
                    if !label.starts_with(char::is_alphabetic) {
                        continue;
                    }
                    if let Some((before, after)) = rest.split_once(&label) {
                        out.push_str(before);
                        if out.ends_with(char::is_alphanumeric) || out.ends_with(')') {
                            out.push(' ');
                        }
                        out.push_str(&label);
                        rest = after;
                    }
                }
                out.push_str(rest);
                return Some((out, p.prose_group));
            }
        }
        if let Some(e) = element(p.id) {
            if e.value().name() == "blockquote" && p.article.is_some() {
                if let Some(source) = next_element(e).filter(|s| {
                    s.value().name() == "span"
                        && s.value().classes().any(|c| c.contains("_attribution__"))
                        && s.child_elements().next().is_none()
                        && !hidden(*s, true, &HashSet::new(), false, false)
                        && !access_marker(*s)
                }) {
                    let source = normalize(&source.text().collect::<String>());
                    if !source.is_empty() && !p.text.ends_with(&source) {
                        return Some((format!("{} {source}", p.text), p.prose_group));
                    }
                }
            }
            if matches!(e.value().name(),"p"|"h2") && p.groups.first()==Some(&id) {
                if let Some(caption)=preceding_photo(e) {
                    return Some((format!("{caption}\n\n{}",p.text),p.prose_group));
                }
            }
            if e.value().name()=="p" && p.unlinked {
                if let Some(label) = rate_heading(e, &p.text) {
                    return Some((format!("{label}\n\n{}",p.text),p.prose_group));
                }
                if let Some(values) = comparison_row(e, &p.text) {
                    return Some((format!("{}\n\n{values}",p.text),p.prose_group));
                }
            }
            if e.value().name()=="div" && p.article.is_some() {
                if let Some((panel, rows)) = canvas_summary(e,&p.text) {
                    emitted_chart = Some(panel);
                    return Some((format!("{} {rows}",p.text),p.prose_group));
                }
            }
            if e.value().name()=="p" && named(e,"wp-block-paragraph") {
                if let Some(rows) = inline_fact_cards(e) {
                    return Some((format!("{}\n\n{rows}",p.text),p.prose_group));
                }
            }
            if e.value().name() == "p" {
                if let Some(panel) = next_element(e) {
                    let rows = match panel.value().name() {
                        "table" if i == last => closing_data_table(panel),
                        "figure" => numeric_image_caption(panel),
                        "div" if !named(panel, "spec-list") => css_bar_rows(panel).or_else(||numbered_plot(panel)),
                        _ if p.article.is_some() => inline_chart_data(panel),
                        _ => None,
                    };
                    let rows = if rows.is_none() && i == last && p.sentence {
                        price_rows::closing_tables(e, &p.text, layout)
                    } else {
                        rows
                    };
                    if let Some(rows) = rows {
                        return Some((format!("{}\n\n{rows}", p.text.trim_end()), p.prose_group));
                    }
                }
            }
            if e.value().name()=="h4" {
                if let Some(rows)=price_rows(e){return Some((format!("{}\n\n{rows}",p.text),p.prose_group))}
            }
            if e.value().name() == "h2" {
                if let Some(note) = expanded_fact(e).or_else(||quote_tiles(e)) {
                    return Some((format!("{}\n\n{note}", p.text), p.prose_group));
                }
                if let Some(labels) = segmented_chart(e) {
                    return Some((format!("{}\n\n{labels}", p.text), p.prose_group));
                }
            }
            if e.value().name() == "div" {
                if let Some(labels) = bar_labels(e, &p.text) {
                    return Some((format!("{}\n\n{labels}", p.text), p.prose_group));
                }
            }
            if e.value().name() == "p" && named(e, "text-muted-foreground") {
                if let Some(fields) = catalog_details(e) {
                    return Some((format!("{fields}\n\n{}", p.text), p.prose_group));
                }
            }
            if e.value().name() == "h3" {
                if let Some(rows) = metric_grid(e) {
                    return Some((format!("{}\n\n{rows}", p.text), p.prose_group));
                }
            }
            if e.value().name() == "p" && (p.article.is_some() || p.groups.get(2) == Some(&id)) {
                if let Some(quote) = e
                    .ancestors()
                    .take(2)
                    .filter_map(ElementRef::wrap)
                    .find(|a| a.attr("data-embed") == Some("twitter"))
                    .and_then(quoted_status)
                {
                    return Some((quote, p.prose_group));
                }
            }
        }
        Some((p.text, p.prose_group))
    }))
}

fn metadata_language(root: ElementRef<'_>) -> Option<String> {
    // Match the fork's first case-insensitive substring match per attribute.
    // An invalid or empty declaration still takes precedence over later ones.
    let raw = root.attr("lang").or_else(|| {
        let mut named = None;
        for meta in root
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|el| el.value().name() == "meta")
        {
            if meta
                .attr("http-equiv")
                .is_some_and(|v| v.to_ascii_lowercase().contains("content-language"))
            {
                return meta.attr("content");
            }
            if named.is_none()
                && meta
                    .attr("name")
                    .is_some_and(|v| v.to_ascii_lowercase().contains("lang"))
            {
                named = Some(meta);
            }
        }
        named.and_then(|meta| meta.attr("content"))
    })?;
    let code = raw.get(..2)?.to_ascii_lowercase();
    LANGUAGES
        .iter()
        .any(|(lang, _)| *lang == code)
        .then_some(code)
}

/// Extract a document without URL context. An empty language uses page metadata.
pub fn parse(html: &str, language: &str) -> Article {
    parse_with_url(html, "", language)
}

/// Extract an article, giving a valid date in its URL precedence over metadata.
pub fn parse_with_url(html: &str, url: &str, language: &str) -> Article {
    parse_inner(html, url, language, None)
}

/// Offline result. Links are publisher declarations, not fetched responses.
#[derive(Debug)]
pub struct Inspection {
    pub article: Article,
    pub links: Vec<String>,
}

/// Parse once and look for public JSON alternatives only when no body was extracted.
pub fn inspect(html: &str, url: &str, language: &str) -> Inspection {
    let mut links = Vec::new();
    let article = parse_inner(html, url, language, Some(&mut links));
    Inspection { article, links }
}

fn parse_inner(html: &str, url: &str, language: &str, links: Option<&mut Vec<String>>) -> Article {
    // Binary PDF streams sometimes include fragments that look like markup.
    if html.starts_with("%PDF-") {
        return Article {
            language: language.to_owned(),
            ..Article::default()
        };
    }
    let mut doc = Html::parse_document(html);
    let recovered = legacy_text::recover(&doc, html);
    let html = if let Some(text) = recovered.as_deref() {
        drop(doc);
        doc = Html::parse_document(text);
        text
    } else {
        html
    };
    let markers = markers::Markers::scan(html);
    let excluded_blocks = if markers.is_accessible_for_free
        && !url.is_empty()
        && html.contains("hasPart")
        && html.contains("cssSelector")
    {
        public_previews::excluded_blocks(&doc, url)
    } else {
        None
    };
    let recovery_blocked = std::cell::LazyCell::new(|| recovery_locked(&doc, html));
    let embedded_blocked = std::cell::LazyCell::new(|| embedded_restricted(&doc, html));
    let mut article = parse_page(
        &doc,
        url,
        language,
        &HashSet::new(),
        false,
        excluded_blocks.as_ref(),
        &|| !*recovery_blocked && !*embedded_blocked,
    );
    // An explicit preview slot holds public paragraphs. Keep other templates
    // inert, and stop at any non-paragraph element such as the signup card.
    if article.text.len() < 800
        && article.text.chars().nth(200).is_none()
        && markers.v_slot_article_text
    {
        let empty = HashSet::new();
        let mut slots = doc
            .root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| {
                e.value().name() == "template"
                    && e.attr("v-slot:article-text").is_some()
                    && e.attr("hidden").is_none()
                    && e.attr("aria-hidden") != Some("true")
                    && !e.attr("style").is_some_and(inline_hidden_style)
                    && e.parent().and_then(ElementRef::wrap).is_some_and(|a| {
                        a.value().name() == "article-view"
                            && a.attr(":is-teaser-reading") == Some("true")
                            && !article.title.is_empty()
                            && a.attr("title") == Some(article.title.as_str())
                    })
                    && e.ancestors()
                        .filter_map(ElementRef::wrap)
                        .all(|a| !hidden(a, true, &empty, false, false))
            });
        if let Some(slot) = slots.next().filter(|_| slots.next().is_none()) {
            let paragraphs: Vec<_> = slot
                .descendants()
                .skip(1)
                .filter_map(ElementRef::wrap)
                .take_while(|e| {
                    e.value().name() == "p"
                        || e.ancestors()
                            .take_while(|a| a.id() != slot.id())
                            .filter_map(ElementRef::wrap)
                            .any(|a| a.value().name() == "p")
                })
                .filter(|e| e.value().name() == "p" && !hidden(*e, true, &empty, false, false))
                .map(|e| visible_heading(e, &empty))
                .filter(|s| s.chars().nth(59).is_some())
                .collect();
            if paragraphs.len() >= 2 {
                let body = paragraphs.join("\n\n");
                if article.text.is_empty() || body.contains(&article.text) {
                    article.text = body;
                } else {
                    article.text.push_str("\n\n");
                    article.text.push_str(&body);
                }
            }
        }
    }
    if article.text.len() < 1200
        && !article.title.is_empty()
        && markers.ng_state
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(content) = angular_story(&doc, &article.title) {
            let body = parse_document(
                &Html::parse_document(&format!("<article>{content}</article>")),
                url,
                language,
                &HashSet::new(),
                false,
            )
            .text;
            if body.len() > article.text.len() && body.contains("\n\n") {
                article.text = body;
            }
        }
    }
    if article.text.chars().nth(299).is_none()
        && markers.article_teaser
        && markers.register_login_info
    {
        if let Some(desc) =
            open_graph(doc.root_element(), "og:description").filter(|s| s.chars().nth(59).is_some())
        {
            let empty = HashSet::new();
            if doc
                .root_element()
                .descendants()
                .filter_map(ElementRef::wrap)
                .any(|p| {
                    p.value().name() == "p"
                        && p.ancestors()
                            .filter_map(ElementRef::wrap)
                            .any(|e| named(e, "article-teaser"))
                        && p.ancestors()
                            .filter_map(ElementRef::wrap)
                            .any(|e| e.value().name() == "article")
                        && std::iter::once(p)
                            .chain(p.ancestors().filter_map(ElementRef::wrap))
                            .all(|e| !hidden(e, true, &empty, false, false))
                        && visible_heading(p, &empty) == desc
                })
            {
                let prompts: Vec<_> = doc
                    .root_element()
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .filter(|e| named(*e, "register-login-info") || named(*e, "widget-container"))
                    .map(|e| normalize(&e.text().collect::<String>()))
                    .collect();
                if article
                    .text
                    .lines()
                    .filter(|l| !l.is_empty())
                    .all(|l| l == desc || prompts.iter().any(|p| p.contains(l)))
                {
                    article.text = desc.to_owned();
                }
            }
        }
    }
    // A date and photograph can be all the server rendered. Only replace
    // those lines when the primary heading corroborates the saved story.
    if !article.text.is_empty()
        && article.text.len() < 512
        && markers.article_body
        && (markers.figcaption || markers.caption)
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(body) = caption_story(&doc, &article.text) {
            let parsed = parse_document(
                &Html::parse_document(&format!("<article>{body}</article>")),
                "",
                &article.language,
                &HashSet::new(),
                false,
            );
            if parsed.text.len() > article.text.len() {
                article.text = parsed.text;
            }
        }
    }
    // Only replace a standalone disclaimer with a corroborated public
    // summary, or extend visible prose that matches the encoded article.
    if !article.text.is_empty()
        && article.text.len() < 1200
        && (article.text.starts_with("Disclaimer:") || markers.encoded_newlines)
        && markers.article_body
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(raw) = structured_body(&doc, &article.title) {
            if article.text.starts_with("Disclaimer:")
                && !article.text.contains("\n\n")
                && open_graph(doc.root_element(), "og:description") == Some(raw.as_str())
                && !raw.contains('<')
            {
                article.text = normalize(&raw);
            } else if raw.contains("&#xA;&#xA;")
                && article.text.chars().nth(119).is_some()
                && !raw.contains('<')
            {
                let decoded = Html::parse_fragment(&raw.replace("&amp;nbsp;", " "));
                let full = decoded.root_element().text().collect::<String>();
                let lead = normalize(&article.text);
                if normalize(&full)
                    .strip_prefix(&lead)
                    .is_some_and(|rest| rest.starts_with(' ') && rest.chars().nth(79).is_some())
                {
                    article.text = full
                        .lines()
                        .map(normalize)
                        .filter(|v| !v.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n\n");
                }
            }
        }
    }
    if article.text.eq_ignore_ascii_case("what to read next") {
        article.text.clear();
    }
    if markers.video_object && video_synopsis::consent_only(&doc, &article.text) {
        article.text.clear();
    }
    let may_stream = article.text.chars().nth(700).is_none() && markers.react_stream;
    let locked = (article.text.is_empty() || may_stream) && *recovery_blocked;
    if markers.video_object
        && (article.text.is_empty() || video_synopsis::publication_only(&article.text))
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some((text, uploaded)) = video_synopsis::extract(&doc, url) {
            article.text = text;
            if let Some(date) = uploaded {
                fill_publication(&mut article, date);
            }
        }
    }
    if may_stream
        && markers.is_accessible_for_free
        && (article.text.is_empty() || stream::caption_only(&doc, &article.text))
    {
        if let Some(deck) = stream::published_deck(&doc, &article.title) {
            if !interstitial(&deck) {
                article.text = deck;
            }
            return article;
        }
    }
    // The same page may explicitly identify public and paid regions.
    // Only a declared, visible preview can survive a locked sibling.
    if markers.is_accessible_for_free
        && (article.text.is_empty() || html.contains("data-nosnippet"))
        && html.contains("cssSelector")
        && html.contains("hasPart")
        && !LOCKED.is_match(html)
    {
        if let Some(text) =
            public_previews::declared_parts(&doc, url, &article.title, &article.text)
        {
            article.text = text;
            return article;
        }
    }
    if article.text.is_empty() && locked {
        return article;
    }
    let mut recovered_publication = None;
    if !article.text.is_empty()
        && !article.text.contains('\n')
        && html.contains("data-template=")
        && html.contains("</template>")
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(text) = embedded::lazy_report(&doc, url, &article) {
            article.text = text;
        }
    }
    if article.text.is_empty() && html.contains("v-slot:default") && !*embedded_blocked {
        if let Some(text) = embedded::default_story(&doc, url) {
            article.text = text;
        }
    }
    if article.text.is_empty()
        && html.contains("</template>")
        && html.contains("NewsArticle")
        && !*embedded_blocked
    {
        if let Some((text, published)) = embedded::template_text(&doc, url) {
            article.text = text;
            recovered_publication = Some(published);
        }
    }
    if article.text.is_empty() && html.contains("-snap") && !*embedded_blocked {
        if let Some(text) = industry_body::snapshot(&doc) {
            article.text = text;
        }
    }
    if article.text.is_empty() && markers.page_1 && !*embedded_blocked {
        if let Some(preview) = linked_preview(&doc, url) {
            article.text = preview;
        }
    }
    if article.text.is_empty() && markers.data_page && !*embedded_blocked {
        if let Some((title, content)) = embedded::route_post(&doc, url) {
            let text = public_body(&content, &article.language);
            if !text.is_empty() {
                article.text = text;
                article.title = title;
            }
        }
    }
    if !article.text.is_empty() && markers.n_details && !*recovery_blocked && !*embedded_blocked {
        if let Some(text) = embedded::complete_report(&doc, html, url, &article) {
            article.text = text;
        }
    }
    let mut check_spacing = false;
    if article.text.is_empty() && !*embedded_blocked {
        if let Some((content, publication)) = published_post(&doc)
            .or_else(|| structured_body(&doc, &article.title))
            .map(|text| (text, None))
            .or_else(|| embedded::flight_article(&doc, html, url, true))
            .or_else(|| {
                if markers.article {
                    embedded::component_body(&doc, url, &article.title).map(|text| (text, None))
                } else {
                    None
                }
            })
        {
            article.text = public_body(&content, &article.language);
            if !article.text.is_empty() {
                recovered_publication = publication;
            }
            check_spacing = may_stream && !locked && !article.text.is_empty();
        } else if !locked && markers.next_data {
            if let Some(body) = embedded::next_post(&doc, url, &article.language) {
                article.text = body;
            }
        }
    }
    if !article.text.is_empty()
        && url.contains("/articles/")
        && markers.related_events
        && markers.next_data
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(body) = embedded::article_over_event(&doc, url, &article) {
            check_spacing = false;
            article.text = body;
        }
    }
    if may_stream && !locked && article.text.chars().nth(700).is_none() {
        // A temporary loading message is not an existing story.
        let previous = if article.text.trim_end_matches('.') == "লোড হচ্ছে" {
            ""
        } else {
            &article.text
        };
        if let Some((title, story)) = stream::extract(&doc, html, url, language, previous) {
            check_spacing = false;
            // Only a completed body can vouch for the streamed headline.
            if title != article.title
                && open_graph(doc.root_element(), "og:title") == Some(title.as_str())
            {
                article.title = title;
            }
            // Keep a distinct published summary, never a footer or byline
            // that happened to win before the completed body was placed.
            let summary = &article.text;
            let description = open_graph(doc.root_element(), "og:description")
                .and_then(|d| d.split(" | ").next());
            let lead = if description
                .is_some_and(|d| d.split_whitespace().eq(summary.split_whitespace()))
            {
                Some(summary.as_str())
            } else if markers.ds_article_lead {
                // The visible lead may have been scored together with a photo
                // caption. Keep just the already extracted editorial paragraph.
                summary.lines().next().filter(|line| {
                    doc.root_element()
                        .descendants()
                        .filter_map(ElementRef::wrap)
                        .any(|p| {
                            p.value().name() == "p"
                                && named(p, "ds-article-lead")
                                && normalize(&p.text().collect::<String>()) == *line
                        })
                })
            } else {
                None
            };
            if let Some(lead) =
                lead.filter(|line| line.chars().nth(49).is_some() && !story.contains(line))
            {
                article.text.truncate(lead.len());
                article.text.push_str("\n\n");
                article.text.push_str(&story);
            } else {
                article.text = story;
            }
        }
    }
    // Only re-space a structured body after the ordinary completion
    // check. Adding spaces earlier can push a summary over its size limit.
    if check_spacing {
        if let Some(spaced) = stream_spacing::restore(&doc, html, url, language, &article.text) {
            article.text = spaced;
        }
    }
    if article.text.is_empty() && markers.ads_branding {
        if let Some(main) = branded_main(&doc, html) {
            let body = Html::parse_document(&main.html());
            article.text =
                parse_document(&body, "", &article.language, &HashSet::new(), false).text;
        } else if !locked && html.contains("--access-wall") {
            if let Some(lead) = public_previews::branded_lead(&doc, url) {
                article.text = lead;
            }
        }
    }
    if article.text.is_empty()
        && markers.ad_columns
        && markers.article_body_class
        && !locked
        && !*embedded_blocked
    {
        if let Some(text) = public_previews::ad_column(&doc, url, &article) {
            article.text = text;
        }
    }
    // Participation rules can win over an article inside an inert form.
    if (article.text.is_empty() || comment_notice(&article.text))
        && layout_retry_allowed(&doc, html)
    {
        let retry = parse_document(&doc, url, language, &HashSet::new(), true);
        // A layout wrapper can hide both the body and its headline on the
        // first pass. Only adopt the recovered title with independent support.
        if !retry.text.is_empty()
            && retry.title != article.title
            && open_graph(doc.root_element(), "og:title") == Some(retry.title.as_str())
        {
            article.title = retry.title;
        }
        article.text = retry.text;
        if article.text.is_empty() && markers.post_body {
            if let Some(body) = sidebar_post(&doc) {
                article.text = body;
            }
        }
    }
    if article.text.is_empty()
        && (html.contains("Sidebar") || html.contains("sidebar") || html.contains("article_body"))
        && !*recovery_blocked
        && !access_denied(html)
    {
        if let Some(text) = wrapped_reporting(&doc) {
            article.text = text;
        }
    }
    if !article.text.is_empty()
        && markers.company_about_company_about_container
        && !*embedded_blocked
        && !*recovery_blocked
    {
        if let Some(profile) = market_profile(&doc, &article) {
            article.text = profile;
        }
    }
    if article.title.contains(" vs ") && markers.inert && !*embedded_blocked && !*recovery_blocked {
        if let Some(rows) = comparison_rows(&doc, &article.title) {
            if !article.text.is_empty() {
                article.text.push_str("\n\n");
            }
            article.text.push_str(&rows);
        }
    }
    if article.text.is_empty() && !locked && markers.data_story_source {
        if let Some(text) = syndicated_excerpt(&doc, &article.title) {
            article.text = text;
        }
    }
    if article.text.is_empty() && markers.fusion_global_content {
        if let Some(body) = embedded::digest_story(&doc, &article.title) {
            article.text = body;
        }
    }
    if article.text.is_empty() && markers.article_body && !locked && !*embedded_blocked {
        if let Some(body) = embedded::microdata_body(&doc, html, &article.title, url) {
            article.text = body;
        }
    }
    if markers.article_wrap && markers.foot_intro {
        if let Some(brief) = footer_displaced_brief(&doc, &article) {
            article.text = brief;
        }
    }
    if article.text.len() < 3000
        && (markers.public_lead
            || (markers.login && markers.id_entry)
            || (article.text.is_empty() && markers.noscript))
    {
        if let Some(lead) = public_lead(&doc, &article) {
            article.text = lead;
        }
    }
    if markers.article_body
        && markers.is_accessible_for_free
        && !article.text.is_empty()
        && !url.is_empty()
        && markers.article_end
        && html.contains("cssSelector")
        && !*recovery_blocked
    {
        if let Some(text) = public_previews::paired_intro(&doc, url, &article.text) {
            article.text = text;
        }
    }
    if markers.first_element && !article.text.is_empty() && article.text.len() < 3000 {
        if let Some(preview) = public_previews::named_deck(&doc, url, &article) {
            (article.title, article.text) = preview;
        }
    }
    if markers.markdown
        && (markers.article_body_class || markers.article_body)
        && !article.text.is_empty()
        && !*recovery_blocked
    {
        if let Some(text) = public_previews::markdown(&doc, url, &article) {
            article.text = text;
        }
    }
    if !locked && !article.text.is_empty() && markers.preview_sections {
        if let Some(body) = public_previews::restore_sections(&doc, &article.text) {
            article.text = body;
        }
    }
    if (article.text.is_empty() && markers.summary && markers.is_accessible_for_free)
        || (article.text.len() < 1000 && markers.paywall_preview)
    {
        if let Some(lead) = public_previews::recover(&doc, &article.text) {
            article.text = lead;
        }
    }
    if article.text.len() < 1200
        && article.text.split("\n\n").nth(3).is_some()
        && (article.text.contains('@') || html.contains("subscription"))
    {
        if let Some(body) = panel_displacement::recover(&doc, &article.text) {
            article.text = body;
        }
    }
    if article.text.ends_with('%')
        && html.contains("\"ItemList\"")
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(profile) = quote_header::profile(&doc, url, &article) {
            // Even prices for other instruments may be the components
            // of an index. Add the subject without losing any prices.
            article.text = format!("{profile}\n\n{}", article.text);
        }
    }
    if markers.paywalled_content {
        if let Some(preview) = paid_preview(&doc, &article.text)
            .or_else(|| public_summary(&doc, &article.text))
            .or_else(|| restricted_excerpt(&doc))
        {
            article.text = preview;
        } else if !article.text.is_empty()
            && markers.disclosure_title
            && markers.is_accessible_for_free
            && public_previews::disclosure_only(&doc, &article.text)
        {
            article.text.clear();
        } else if markers.popup && !article.text.is_empty() {
            // A subscription dialog outside an entirely restricted main
            // region must not turn an empty result into a successful parse.
            let root = doc.root_element();
            let restricted = root.descendants().filter_map(ElementRef::wrap).any(|e| {
                e.value().name() == "main"
                    && e.child_elements().count() == 1
                    && e.child_elements().any(|c| named(c, "paywalled-content"))
            });
            if restricted
                && root.descendants().filter_map(ElementRef::wrap).any(|e| {
                    e.value().classes().any(|c| c.ends_with("-popup")) && {
                        let dialog = normalize(&e.text().collect::<Vec<_>>().join(" "));
                        article.text.lines().all(|line| dialog.contains(line))
                    }
                })
            {
                article.text.clear();
            }
        }
    }
    if markers.click_handler
        && markers.article_body
        && markers.is_accessible_for_free
        && !url.is_empty()
        && !article.text.is_empty()
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some((at, more)) = embedded::expanded_sections(&doc, url, &article) {
            article.text.insert_str(at, &more);
        }
    }
    if markers.article_free {
        if let Some(body) = embedded::free_continuation(&doc, html, url, &article.text) {
            article.text = body;
        }
    }
    if !article.text.is_empty() && markers.transcrip && markers.aria_controls {
        if let Some(transcript) = controlled_transcript(&doc, &article.title) {
            if !article.text.contains(&transcript) && !*recovery_blocked && !*embedded_blocked {
                article.text.push_str("\n\n");
                article.text.push_str(&transcript);
            }
        }
    }
    if !article.text.is_empty() && markers.editorial_context {
        retain_editorial_context(&doc, &mut article);
    }
    if !article.text.is_empty() && article.text.len() < 3000 && markers.shortdescription {
        if let Some(lead) = editorial_preview(&doc, &article.text) {
            article.text.insert_str(0, &format!("{lead}\n\n"));
        }
    }
    if article.text.len() >= 45 && (markers.figcaption_tag || markers.image_caption) {
        anchored_photos(&doc, url, &article.title, &mut article.text);
    }
    if !article.text.is_empty() && markers.editorial_photos {
        editorial_photos(&doc, &mut article.text);
    }
    if !article.text.is_empty() && markers.editorial_panels {
        editorial_panels::restore(&doc, &mut article.text);
    }
    if markers.n_details
        || story_focus::has_widget(&markers)
        || markers.story_focus
        || markers.photostory_view
        || (markers.article_data_table && markers.custom_excerpt)
        || (markers.c_collapse_content && markers.c_expandable && markers.o_lt_show_main)
        || (markers.post_excerpt && markers.register_login)
        || (markers.header_style_display_contents && markers.paragraph_wrapper_end)
        || markers.login_signage
        || (markers.weather_widget && article.text.contains('℃'))
        || markers.article_header_excerpt
        || markers.breach_wall_wrapper
        || (article.text.starts_with("https://") && markers.ck_content)
        || (article.text.starts_with("Get notified") && markers.article_content)
        || (article
            .text
            .lines()
            .next()
            .is_some_and(|l| l.ends_with("..."))
            && markers.markdown)
        || markers.text_paragraph
    {
        if let Some(body) = story_focus::recover(&doc, html, url, &article, &markers) {
            article.text = body;
        }
    }
    if !url.is_empty() && !article.title.is_empty() && markers.sticky_post {
        if let Some(body) = story_focus::pinned(&doc, html, url, &article.title) {
            article.text = body;
        }
    }
    if markers.article_end
        && !url.is_empty()
        && article.dates.is_empty()
        && (40..=1200).contains(&article.text.len())
        && (!article.text.contains('\n') || article.text.matches("\n\n").count() == 1)
    {
        if let Some((title, body, date)) = story_focus::linked_report(&doc, url, &article) {
            if !*recovery_blocked && !*embedded_blocked {
                article.title = title;
                article.text = body;
                article.dates = date.into_iter().collect();
                article.publish_date = date::resolve(url, &article.dates);
            }
        }
    }
    if markers.writer_bio && !article.text.is_empty() && !*recovery_blocked && !*embedded_blocked {
        if let Some((body, date)) = story_focus::report_before_bio(&doc, url, &article) {
            article.text = body;
            if let Some(stamp) = date {
                fill_publication(&mut article, stamp);
            }
        }
    }
    if !url.is_empty()
        && !article.text.is_empty()
        && html.contains("FAQPage")
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(rows) = report_faq::supplement(&doc, url, &article) {
            article.text.push_str("\n\n");
            article.text.push_str(&rows);
        }
    }
    if !article.text.is_empty() && markers.editorial_insets {
        editorial_insets(&doc, &mut article.text);
    }
    if !article.text.is_empty() && markers.data_glossary_root && !*embedded_blocked {
        if let Some(body) = decks::panels(&doc, &article.text) {
            article.text = body;
        }
    }
    if (article.text.is_empty() || article.text.len() < 3000 && markers.article_gallery)
        && markers.gallery_captions
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(body) = photo_reports::body(&doc, &article.title, &article.text) {
            article.text = body;
        }
    }
    if !article.text.is_empty() && article.text.len() < 1800 {
        let recovered = if markers.metadata_container && markers.modal_body {
            collections_report::release(&doc, &article.title, &article.text)
        } else if markers.guide_grid {
            collections_report::guide(&doc, &article.title, &article.text)
        } else {
            None
        };
        if let Some(body) = recovered {
            article.text = body;
        }
    }
    if markers.elementor_widget_theme_post_content && markers.ul_dir && markers.table {
        collections_report::restore_blocks(&doc, &mut article.text);
    }
    if !article.text.is_empty()
        && (article.text.starts_with("By ") && markers.figcaption
            || article.text.contains("Registration number:")
            || article.text.contains("Bid Description:")
            || markers.article_details
            || (markers.wp_block_table && markers.source)
            || (markers.ck_editor && markers.arabic_source)
            || (markers.et_pb_post_content && markers.et_pb_text_inner)
            || (markers.note_as_of && markers.jumplink))
    {
        article_details::restore(&doc, &mut article.text);
    }
    if article.text.len() > 120
        && article.text.contains("\n\n")
        && markers.p_sub_title
        && !*recovery_blocked
    {
        article_details::briefing(&doc, &mut article.text);
    }
    if !article.text.is_empty()
        && (markers.figcaption && (markers.table || markers.display_flex)
            || markers.report_figures
            || (markers.field_item && markers.display_flex)
            || (markers.rich_text && markers.article_body_class)
            || (markers.hd_body_html && markers.table)
            || (markers.accordion_section_content && markers.detail_text)
            || (markers.share_price_today && markers.financial_highlights)
            || (markers.label && markers.h1_strong)
            || (markers.figure
                && ((markers.svg_text && markers.svg) || (markers.plot && markers.legend))))
    {
        report_figures::restore(&doc, &mut article.text);
    }
    if !article.text.is_empty()
        && (markers.article_summary
            || markers.report_details
            || (markers.bold_colon && markers.li && markers.p_strong))
    {
        report_figures::restore_details(&doc, &mut article.text);
    }
    if !article.text.is_empty() && markers.opening_blocks && !*recovery_blocked {
        recovery::restore(&doc, &mut article.text);
    }
    if !article.text.is_empty() && markers.story_notes && !*recovery_blocked {
        story_notes::restore(&doc, &mut article.text);
    }
    if !article.text.is_empty()
        && (markers.openers
            || (markers.field_name_body && markers.field_type_text_with_summary)
            || (markers.entry_content
                && (html.match_indices("<h1").nth(1).is_some() || markers.blank_div))
            || (markers.inner_link_tag && markers.h3)
            || (markers.article_body_class && markers.body_opener))
        && !*recovery_blocked
    {
        decks::openers(&doc, &mut article.text, &HashSet::new());
    }
    if !article.text.is_empty()
        && (markers.anchored_lines
            || (markers.founded_in && markers.managing_director)
            || (markers.figcaption_tag && markers.photo_layout)
            || (markers.google_anno_sc && markers.article_body_class)
            || (markers.wp_element_caption && markers.lightbox_trigger)
            || (markers.figcaption_tag && markers.entry_content && markers.noscript)
            || (markers.featured_video && markers.featured_media)
            || (markers.body_items_wrapper && markers.figcaption_tag))
    {
        anchored_lines::restore(&doc, &mut article.text);
    }
    if !article.text.is_empty()
        && (article.text.ends_with(':') || (markers.link_colon && markers.h3))
        && !*recovery_blocked
    {
        price_rows::restore(&doc, &mut article.text);
    }
    if markers.price_cells && article.text.contains("\n\n") {
        price_rows::compact(&doc, url, &mut article, || {
            *embedded_blocked || LOCKED.is_match(html)
        });
    }
    if article.text.ends_with([':', '：']) && !*recovery_blocked && !*embedded_blocked {
        price_rows::final_list(&doc, url, &mut article.text);
    }
    if article
        .text
        .rsplit("\n\n")
        .next()
        .is_some_and(|p| p.matches('.').nth(1).is_some())
        && markers.cellpadding_0
        && !*recovery_blocked
    {
        price_rows::ranking(&doc, &mut article.text);
    }
    if !article.text.is_empty()
        && article.text.len() < 400
        && url.trim_end_matches('/').ends_with("/seasonality")
        && markers.quote_hdr
        && !*recovery_blocked
    {
        if let Some(body) = quote_header::snapshot(&doc, url, &article.title, &article.text) {
            article.text = body;
        }
    }
    // Leave embedded story recovery and the caller's retries available.
    if markers.figcaption && placeholder_credit(&doc, &article.text) {
        article.text.clear();
    }
    if markers.fusion_global_content
        && (article.text.is_empty() || markers.is_accessible_for_free)
        && !*recovery_blocked
        && !access_denied(html)
    {
        if let Some((body, publication)) =
            fusion_story::recover(&doc, url, &article, !*embedded_blocked)
        {
            article.text = body;
            recovered_publication = publication.or(recovered_publication);
        }
    }
    if article.text.is_empty() && markers.next_data && !*recovery_blocked && !*embedded_blocked {
        if let Some(body) = application_state::recover(&doc, html, url) {
            article.text = body;
        }
    }
    if article.text.is_empty()
        && (html.contains("__NUXT_DATA__") || html.contains("data-nuxt-data"))
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(body) = nuxt_state::recover(&doc, url) {
            article.text = body;
        }
    }
    if article.text.is_empty() && html.contains("articleContents") {
        if let Some((title, text)) = staged_article::recover(&doc, html, url) {
            article.title = title;
            article.text = text;
        }
    }
    if article.text.is_empty()
        && (html.contains("articleBody") || html.contains("-article-content"))
        && !*recovery_blocked
        // An unrelated paid card does not make a visible column private.
        // Check the column and its ancestors, plus page-level declarations.
        && !access_denied(html)
    {
        if let Some(text) = inline_ad_layout::public_column(&doc, url, &article.language) {
            article.text = text;
        }
    }
    if markers.comment_body
        && (article.text.is_empty() || interstitial(&article.text) || notice_only(&article.text))
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(text) = owner_layout::corroborated_post(doc.root_element(), url) {
            article.text = text;
        }
    }
    if article.text.is_empty() && markers.visibility && !*recovery_blocked && !access_denied(html) {
        if let Some(text) = public_previews::loading_lead(&doc, url, &article.title) {
            article.text = text;
        }
    }
    if article.text.is_empty()
        && (article.title.ends_with("...") || article.title.ends_with('…'))
        && !*recovery_blocked
        && !*embedded_blocked
    {
        if let Some(text) = public_previews::dispatch(&doc, url, &article.title) {
            article.text = text;
        }
    }
    // Last chances only. A short metadata excerpt must not displace
    // a complete component, visible report or published post.
    if article.text.is_empty() && !*recovery_blocked && !*embedded_blocked {
        if let Some(text) = layout_recovery::Page::new(&doc, url).form_story(&article.title) {
            article.text = text;
        } else if markers.article_body {
            if let Some(body) = embedded::publisher_suffix_body(&doc, url, &article.title) {
                article.text = public_body(&body, &article.language);
            }
        }
    }
    if !article.text.is_empty()
        && markers.is_accessible_for_free
        && (html.contains("paywall-content-fallback") || html.contains("summary_fader"))
    {
        public_previews::subscription_notice(&doc, url, &mut article.text);
    }
    disclaimer::strip(&doc, &mut article.text, || {
        *recovery_blocked || *embedded_blocked
    });
    if markers.is_accessible_for_free
        && (markers.react_stream || html.contains("cssSelector"))
        && (article.text.is_empty() || notice_only(&article.text))
        && !url.is_empty()
    {
        if let Some(deck) = public_previews::header_deck(&doc, url, &article.title) {
            article.text = deck;
        }
    }
    let challenge = matches!(
        article.title.as_str(),
        "Radware Block Page" | "Radware Captcha Page"
    ) && article
        .text
        .starts_with("...but your activity and behavior on this ")
        && article.text.contains("made us think that you are a bot.");
    // A subscription price may win the body score twice, once per viewport.
    // Reject only an output made entirely of the offer, preserving previews.
    let first = article.text.split("\n\n").next().unwrap_or_default().trim();
    let offer_only = !first.is_empty()
        && article.text.split("\n\n").all(|s| s.trim() == first)
        && markers.paywall_label
        && doc
            .root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| named(*e, "paywall__label"))
            .any(|e| {
                let offer = normalize(&e.text().collect::<String>());
                first == offer
            });
    // A download wrapper may expose a PDF as one long base64 token.
    // Keep prose that quotes a header, and leave real article links usable.
    let encoded_pdf = article.text.len() >= 512
        && (article.text.starts_with("JVBERi0x") || article.text.starts_with("JVBERi0y"))
        && article
            .text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='));
    if encoded_pdf
        || unusable_response(&article.text)
        || offer_only
        || challenge
        || masked_quotes_only(&article.text)
        || notice_only(&article.text)
        || non_story::standalone(&article.text)
        || (excluded_blocks.is_some() && non_story::translated_credit(&article.text))
        || interstitial(&article.text)
        || (article.text.ends_with("...") || article.text.ends_with('…'))
            && html.contains("spinner")
            && loading_screen(&doc, &article.text)
        || breadcrumb_only(&doc, &article.text)
        || (!markers.article_body && story_focus::homepage_card(&doc, url, &article))
    {
        article.text.clear();
    }
    if let Some(raw) = recovered_publication {
        fill_publication(&mut article, raw);
    }
    // The caller uses the local calendar day. Leave the fork's raw candidate
    // list and all body-selection decisions independent of this final check.
    if markers.time_element && markers.publication && !article.text.is_empty() {
        if let Some(stamp) = date::corroborated_publication(&doc, url, &article) {
            article.publish_date = Some(stamp);
        }
    }
    if let Some(links) = links {
        if article.text.is_empty() && !challenge && !offer_only && !*embedded_blocked {
            *links = article_links::discover_in(&doc, html, url);
        }
    }
    article
}

// A layout marked "sidebar" can wrap the main syndicated story too. Require
// the visible headline and copy to match page metadata; keep any ellipsis.
fn syndicated_excerpt(doc: &Html, title: &str) -> Option<String> {
    let root = doc.root_element();
    if title.is_empty() || open_graph(root, "og:title")? != title {
        return None;
    }
    let description = normalize(&open_graph(root, "og:description")?.replace("&amp;", "&"));
    let prefix = description.trim_end_matches("...").trim_end();
    let mut copies = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "p" && named(*e, "news__copy"));
    let copy = copies.next()?;
    let empty = HashSet::new();
    if copies.next().is_some()
        || std::iter::once(copy)
            .chain(copy.ancestors().filter_map(ElementRef::wrap))
            .any(|e| {
                let layout = e.value().name() == "div"
                    && e.attr("id") == Some("content")
                    && named(e, "site__content")
                    && named(e, "sidebar")
                    && e.value().attrs().count() == 2
                    && e.value().classes().all(|c| {
                        matches!(c, "sidebar" | "site__content" | "site__content--sidebar")
                    });
                !layout
                    && (hidden(e, true, &empty, false, false)
                        || access_marker(e)
                        || hidden_control(e)
                        || matches!(e.value().name(), "aside" | "footer"))
            })
    {
        return None;
    }
    let container = copy.parent().and_then(ElementRef::wrap)?;
    let item = container.parent().and_then(ElementRef::wrap)?;
    let heading = item.child_elements().next()?;
    if item.parent().and_then(ElementRef::wrap)?.attr("data-index") != Some("main")
        || heading.value().name() != "h1"
        || hidden(heading, true, &empty, false, false)
        || visible_heading(heading, &empty) != title
    {
        return None;
    }
    let source = container
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "a" && e.attr("data-story-source").is_some())?
        .attr("href")?;
    let mut nodes = copy.children();
    let text = normalize(nodes.next()?.value().as_text()?);
    if let Some(link) = nodes.next() {
        let link = ElementRef::wrap(link)?;
        if nodes.next().is_some()
            || !link
                .descendants()
                .filter_map(ElementRef::wrap)
                .any(|e| e.value().name() == "a" && e.attr("href") == Some(source))
        {
            return None;
        }
    }
    (prefix.chars().count() >= 100 && text.starts_with(prefix)).then_some(text)
}

// Reconnect an editorial header separated from its story by an image
// or a gallery. Metadata is evidence, not body text.
fn retain_editorial_context(doc: &Html, article: &mut Article) {
    let root = doc.root_element();
    let empty = HashSet::new();
    let visible = |e: ElementRef| {
        std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .all(|v| {
                !hidden(v, true, &empty, false, false)
                    && !access_marker(v)
                    && v.attr("inert").is_none()
            })
    };
    let desc = open_graph(root, "og:description")
        .map(normalize)
        .unwrap_or_default();
    let mut slides = Vec::new();
    for e in root.descendants().filter_map(ElementRef::wrap) {
        // A detached introduction can precede the selected story in a separate
        // column. Confirm it against the publisher or the selected listicle.
        if matches!(e.value().name(), "p" | "div")
            && e.value().classes().any(|name| {
                matches!(
                    name,
                    "post-detail-sapo"
                        | "post-lead"
                        | "listicle-intro"
                        | "picture-title"
                        | "article__sapo"
                        | "postLead"
                )
            })
            && visible(e)
            && !hidden_control(e)
            && !e.ancestors().filter_map(ElementRef::wrap).any(|a| {
                matches!(a.value().name(), "a" | "nav" | "aside" | "footer") || hidden_control(a)
            })
            && e.descendants()
                .skip(1)
                .filter_map(ElementRef::wrap)
                .all(|c| {
                    matches!(c.value().name(), "p" | "em" | "span" | "strong" | "b")
                        && !hidden_control(c)
                        && !access_marker(c)
                        && !hidden(c, true, &empty, false, false)
                })
        {
            let lead = visible_heading(e, &empty);
            let after_heading = |n: ElementRef| {
                n.prev_siblings()
                    .find_map(ElementRef::wrap)
                    .is_some_and(|h| h.value().name() == "h1")
            };
            let confirmed = if named(e, "postLead") {
                has_itemprop(e, "alternativeHeadline")
                    && e.prev_siblings().find_map(ElementRef::wrap).is_none()
                    && root.descendants().filter_map(ElementRef::wrap).any(|meta| {
                        meta.value().name() == "meta"
                            && meta.attr("name") == Some("description")
                            && meta.attr("content").is_some_and(|v| normalize(v) == lead)
                    })
            } else if named(e, "listicle-intro") {
                e.ancestors()
                    .filter_map(ElementRef::wrap)
                    .find(|a| named(*a, "listicle-container"))
                    .is_some_and(|a| {
                        a.descendants().filter_map(ElementRef::wrap).any(|p| {
                            p.value().name() == "p"
                                && p.text().any(|t| {
                                    t.chars().nth(31).is_some() && article.text.starts_with(t)
                                })
                        })
                    })
            } else if named(e, "picture-title") {
                e.prev_siblings()
                    .find_map(ElementRef::wrap)
                    .is_some_and(|media| {
                        named(media, "picture")
                            && visible(media)
                            && media.child_elements().any(|img| {
                                img.value().name() == "img"
                                    && img.attr("alt") == Some(lead.as_str())
                                    && !hidden_control(img)
                                    && visible(img)
                            })
                    })
                    && e.ancestors()
                        .take(2)
                        .filter_map(ElementRef::wrap)
                        .any(after_heading)
            } else {
                after_heading(e)
                    && desc.chars().nth(39).is_some()
                    && (lead == desc || has_itemprop(e, "description") && lead.starts_with(&desc))
            };
            if confirmed
                && lead.chars().nth(31).is_some()
                && !article.text.contains(&lead)
                && article.title != lead
            {
                article.text.insert_str(0, &format!("{lead}\n\n"));
                return;
            }
        }
        if e.value().name() == "h1"
            && e.attr("id") == Some("content")
            && named(e, "article-heading")
            && !article.title.is_empty()
            && !article.text.is_empty()
            && visible(e)
            && open_graph(root, "og:title").is_some_and(|t| t.starts_with(&article.title))
            && e.ancestors().filter_map(ElementRef::wrap).any(|a| {
                a.value().name() == "main"
                    && a.descendants().filter_map(ElementRef::wrap).any(|p| {
                        p.value().name() == "p"
                            && p.text()
                                .any(|t| t.chars().nth(39).is_some() && article.text.contains(t))
                    })
            })
        {
            let lead = visible_heading(e, &empty);
            if lead.split(|c: char| !c.is_ascii_digit()).any(|year| {
                year.len() == 4
                    && year
                        .parse::<u16>()
                        .is_ok_and(|n| (1000..=2099).contains(&n))
                    && !article.title.contains(year)
                    && !article.text.contains(year)
            }) {
                article.text.insert_str(0, &format!("{lead}\n\n"));
                return;
            }
        }
        if desc.chars().nth(39).is_none() {
            continue;
        }
        // A detached deck can sit outside the winning body. Require an
        // exact visible copy and reject sidebars and linked cards.
        let standalone = match e.value().name() {
            "div" => {
                named(e, "article-abstract")
                    || named(e, "article-descr")
                    || named(e, "lead") && e.child_elements().any(|c| c.value().name() == "p")
            }
            "h2" => {
                has_itemprop(e, "name")
                    && e.parent().and_then(ElementRef::wrap).is_some_and(|p| {
                        p.value().name() == "header"
                            && p.child_elements().any(|h| h.value().name() == "h1")
                    })
            }
            _ => false,
        };
        if standalone
            && visible(e)
            && !e
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|a| matches!(a.value().name(), "a" | "nav" | "aside" | "footer"))
            && e.descendants().filter_map(ElementRef::wrap).all(|c| {
                !access_marker(c)
                    && !hidden_control(c)
                    && (c.value().name() != "a" || visible_heading(c, &empty) != desc)
            })
            && visible_heading(e, &empty) == desc
            && !article.text.contains(&desc)
            && article.title != desc
        {
            article.text.insert_str(0, &format!("{desc}\n\n"));
            return;
        }
        if named(e, "resume_article")
            && e.child_elements().any(|p| p.value().name() == "p")
            && e.next_siblings()
                .filter_map(ElementRef::wrap)
                .take(4)
                .any(|s| {
                    s.value().name() == "article"
                        && s.child_elements().any(|p| {
                            p.value().name() == "p"
                                && p.text().any(|t| {
                                    t.chars().nth(39).is_some() && article.text.contains(t)
                                })
                        })
                })
            && visible(e)
            && visible_heading(e, &empty) == desc
            && !article.text.contains(&desc)
        {
            article.text.insert_str(0, &format!("{desc}\n\n"));
            return;
        }
        if named(e, "gallery-image__text")
            && e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| p.value().name() == "figcaption")
            && visible(e)
            && article.text.starts_with(desc.trim_end_matches(['.', '…']))
        {
            slides.push(e);
        }
    }
    if (2..=32).contains(&slides.len())
        && root.descendants().filter_map(ElementRef::wrap).any(|e| {
            e.value().name() == "h2" && visible(e) && visible_heading(e, &empty) == article.text
        })
    {
        for p in slides.into_iter().flat_map(|s| s.child_elements()) {
            if matches!(p.value().name(), "p" | "h2")
                && visible(p)
                && !p.child_elements().any(|a| a.value().name() == "a")
            {
                let text = visible_heading(p, &empty);
                if !text.is_empty() && !article.text.contains(&text) {
                    article.text.push_str("\n\n");
                    article.text.push_str(&text);
                }
            }
        }
    }
}

fn editorial_preview(doc: &Html, text: &str) -> Option<String> {
    let desc = open_graph(doc.root_element(), "og:description")?;
    let empty = HashSet::new();
    let node = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|e| {
            e.value()
                .classes()
                .any(|c| c.ends_with("_shortdescription"))
        })?;
    let owner = node
        .ancestors()
        .filter_map(ElementRef::wrap)
        .take(4)
        .find(|e| named(*e, "article-detail"))?;
    let lead = visible_heading(node, &empty);
    let (suffix, _) = lead.char_indices().rev().nth(63)?;
    if !desc.ends_with(&lead[suffix..])
        || text.contains(&lead)
        || std::iter::once(node)
            .chain(node.ancestors().filter_map(ElementRef::wrap))
            .any(|e| hidden(e, true, &empty, false, false) || access_marker(e))
    {
        return None;
    }
    owner
        .descendants()
        .filter_map(ElementRef::wrap)
        .any(|p| {
            p.value().name() == "p"
                && visible_heading(p, &empty) == text.lines().next().unwrap_or_default()
        })
        .then_some(lead)
}

// A collapsed transcript must have a corresponding public control. Bind
// podcast text to the exact title, video text to a single time-coded panel.
fn controlled_transcript(doc: &Html, title: &str) -> Option<String> {
    let root = doc.root_element();
    let empty = HashSet::new();
    let mut buttons = root.descendants().filter_map(ElementRef::wrap).filter(|b| {
        b.value().name() == "button"
            && b.attr("aria-expanded") == Some("false")
            && b.attr("aria-controls").is_some()
            && b.text()
                .any(|t| t.to_ascii_lowercase().contains("transcrip"))
    });
    let button = buttons.next()?;
    if buttons.next().is_some()
        || std::iter::once(button)
            .chain(button.ancestors().filter_map(ElementRef::wrap))
            .any(hidden_control)
    {
        return None;
    }
    let target = button.attr("aria-controls")?;
    let timed = target == "transcription-content";
    let mut panels = root.descendants().filter_map(ElementRef::wrap).filter(|e| {
        if timed {
            named(*e, target)
        } else {
            e.attr("id") == Some(target)
        }
    });
    let panel = panels.next()?;
    if panels.next().is_some()
        || panel.attr("hidden").is_some()
        || panel.attr("inert").is_some()
        || panel
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(hidden_control)
    {
        return None;
    }
    if timed {
        if !panel
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|e| named(e, "video-container"))
        {
            return None;
        }
    } else if panel.attr("aria-labelledby") != Some(button.attr("id")?)
        || title.is_empty()
        || !button.text().collect::<String>().contains(title)
    {
        return None;
    }
    let mut lines = Vec::new();
    for row in panel.child_elements() {
        if hidden(row, true, &empty, false, false) {
            return None;
        }
        if timed {
            let mut cells = row.child_elements();
            let time = visible_heading(cells.next()?, &empty);
            let p = cells.next()?;
            if p.value().name() != "p"
                || hidden(p, true, &empty, false, false)
                || time.len() != 5
                || !time.bytes().enumerate().all(|(i, b)| {
                    if i == 2 {
                        b == b':'
                    } else {
                        b.is_ascii_digit()
                    }
                })
            {
                return None;
            }
            lines.push(format!("{} {}", time, visible_heading(p, &empty)));
        } else if row.value().name() == "p" {
            lines.push(visible_heading(row, &empty));
        }
    }
    (lines.len() >= 4).then(|| lines.join("\n\n"))
}

fn market_profile(doc: &Html, article: &Article) -> Option<String> {
    let elements = || {
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
    };
    let empty = HashSet::new();
    let visible = |e| !hidden(e, false, &empty, false, false) && !access_marker(e);
    let notice = elements().find(|e| named(*e, "dsc_txt_wrp"))?;
    let disclaimer = notice
        .child_elements()
        .filter(|e| e.value().name() == "p" && visible(*e))
        .map(|p| visible_heading(p, &empty))
        .collect::<Vec<_>>()
        .join("\n\n");
    if disclaimer != article.text {
        return None;
    }
    let heading = elements().find(|e| e.value().name() == "h1" && visible(*e))?;
    let headline = visible_heading(heading, &empty);
    let name = headline
        .split_whitespace()
        .take(2)
        .collect::<Vec<_>>()
        .join(" ");
    if !name.contains(' ') || !article.title.starts_with(&name) {
        return None;
    }
    let profile = elements().find(|e| {
        e.value()
            .classes()
            .any(|c| c.starts_with("CompanyAbout_company_about_container__"))
    })?;
    // Permit only a plain sidebar wrapper. Preserve every other visibility check.
    if !visible(profile)
        || !profile.ancestors().filter_map(ElementRef::wrap).all(|e| {
            visible(e)
                || (e.value().name() == "div"
                    && e.attr("class") == Some("sidebar")
                    && e.value().attrs().count() == 1)
        })
    {
        return None;
    }
    let mut rows: Vec<_> = profile
        .child_elements()
        .filter(|p| p.value().name() == "p" && visible(*p) && p.child_elements().next().is_none())
        .map(|p| visible_heading(p, &empty))
        .filter(|s| s.contains(&name))
        .collect();
    if rows.len() < 2 {
        return None;
    }
    // The same profile can name peers and promoters in FAQ sentences.
    // Match the full subject against the heading, excluding live quote rows.
    for answer in elements().filter(|e| {
        e.value()
            .classes()
            .any(|c| c.starts_with("Accordion_accordion_content__"))
    }) {
        if !visible(answer)
            || !answer.ancestors().filter_map(ElementRef::wrap).all(visible)
            || !answer.child_elements().all(|e| {
                e.value().name() == "a" && visible(e) && e.child_elements().next().is_none()
            })
        {
            continue;
        }
        let text = visible_heading(answer, &empty);
        if let Some((company, names)) = text
            .split_once(" of ")
            .and_then(|(_, rest)| rest.split_once(" are "))
        {
            if company.starts_with(&name)
                && headline.starts_with(company)
                && names.starts_with(char::is_alphabetic)
                && !rows.contains(&text)
            {
                rows.push(text);
            }
        }
    }
    Some(rows.join("\n\n"))
}

// Short, untagged bulletins can lose to a longer publisher profile. Require
// the entire selected text to be that profile before replacing it.
fn footer_displaced_brief(doc: &Html, article: &Article) -> Option<String> {
    if article.title.is_empty() || article.text.is_empty() {
        return None;
    }
    let desc = normalize(open_graph(doc.root_element(), "og:description")?);
    desc.chars().nth(29)?;
    let elements = || {
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
    };
    if !elements()
        .any(|e| named(e, "footIntro") && normalize(&e.text().collect::<String>()) == article.text)
    {
        return None;
    }
    let empty = HashSet::new();
    let visible = |e| {
        !hidden(e, true, &empty, false, false)
            && !access_marker(e)
            && !id_or_class(e).any(|v| RESTRICTED.is_match(v))
    };
    let mut bodies = elements().filter(|e| named(*e, "articleWrap"));
    let body = bodies.next()?;
    let brief = normalize(&body.text().collect::<String>());
    if bodies.next().is_some()
        || body.child_elements().next().is_some()
        || !visible(body)
        || !body.ancestors().filter_map(ElementRef::wrap).all(visible)
        || brief != desc
    {
        return None;
    }
    let heading = body
        .prev_siblings()
        .filter_map(ElementRef::wrap)
        .take(2)
        .find(|e| e.value().name() == "h1")?;
    (visible(heading) && visible_heading(heading, &empty) == article.title).then_some(brief)
}

// A recommendation or registration alert can outscore a short public lead.
// Only displace a selection fully accounted for by one such widget.
fn public_summary(doc: &Html, selected: &str) -> Option<String> {
    if selected.is_empty() {
        return None;
    }
    let root = doc.root_element();
    let mut walls = root.descendants().filter_map(ElementRef::wrap).filter(|e| {
        named(*e, "paywalled-content")
            && e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| p.value().name() == "article")
    });
    let wall = walls.next()?;
    let story = wall.parent().and_then(ElementRef::wrap)?;
    if walls.next().is_some() {
        return None;
    }
    let selected = normalize(selected);
    let empty = HashSet::new();
    for e in root.descendants().filter_map(ElementRef::wrap) {
        let lead = if named(e, "excerpt") {
            let more = next_element(e).filter(|m| named(*m, "read-more"));
            let Some(more) = more else { continue };
            let excerpt = normalize(&e.text().collect::<String>());
            let link = normalize(&more.text().collect::<Vec<_>>().join(" "));
            if selected != excerpt && selected != format!("{excerpt} {link}") {
                continue;
            }
            let heading = story.child_elements().find(|h| h.value().name() == "h1")?;
            next_element(heading)?
                .child_elements()
                .find(|p| p.value().classes().any(|c| c.ends_with("-summary-text")))?
        } else if named(e, "doi-message")
            && named(e, "alert")
            && selected == normalize(&e.text().collect::<Vec<_>>().join(" "))
        {
            let section = wall.prev_siblings().find_map(ElementRef::wrap)?;
            if section.value().name() != "section" {
                return None;
            }
            let mut paragraphs = section.child_elements().filter(|p| p.value().name() == "p");
            let lead = paragraphs.next()?;
            if paragraphs.next().is_some() {
                return None;
            }
            lead
        } else {
            continue;
        };
        if lead.value().name() == "p"
            && lead.child_elements().next().is_none()
            && std::iter::once(lead)
                .chain(lead.ancestors().filter_map(ElementRef::wrap))
                .all(|v| !hidden(v, true, &empty, false, false) && !access_marker(v))
        {
            let text = normalize(&lead.text().collect::<String>());
            return (!text.is_empty()).then_some(text);
        }
    }
    None
}

// A fully restricted article can leave unrelated profiles or subscription
// offers as the highest scoring text. Keep only its verified public excerpt.
fn restricted_excerpt(doc: &Html) -> Option<String> {
    let root = doc.root_element();
    let mut wrappers = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| named(*e, "article-wrapper"));
    let wrapper = wrappers.next()?;
    if wrappers.next().is_some() {
        return None;
    }
    let body = wrapper
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|e| named(*e, "article-content"))?;
    let wall = body
        .child_elements()
        .find(|e| named(*e, "paywalled-content"))?;
    if article_declaration(wall, |item| {
        let part = &item["hasPart"];
        item["isAccessibleForFree"] == false
            && part["@type"] == "WebPageElement"
            && part["isAccessibleForFree"] == false
            && part["cssSelector"] == ".paywalled-content"
    }) != Some(true)
    {
        return None;
    }
    let excerpt = wrapper
        .child_elements()
        .find(|e| named(*e, "article-header"))?
        .child_elements()
        .find(|e| named(*e, "article-excerpt"))?;
    let segments = HashSet::new();
    if std::iter::once(excerpt)
        .chain(excerpt.ancestors().filter_map(ElementRef::wrap))
        .any(|e| hidden(e, true, &segments, false, false) || access_marker(e))
    {
        return None;
    }
    let mut public = Vec::new();
    for p in body
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "p")
    {
        if p.ancestors()
            .filter_map(ElementRef::wrap)
            .any(|a| a.id() == wall.id() || a.value().name() == "noscript")
        {
            continue;
        }
        if p.parent()?.id() != body.id()
            || p.next_siblings().all(|n| n.id() != wall.id())
            || std::iter::once(p)
                .chain(p.ancestors().filter_map(ElementRef::wrap))
                .any(|e| hidden(e, true, &segments, false, false) || access_marker(e))
        {
            return None;
        }
        public.push(visible_heading(p, &segments));
    }
    if !public.is_empty() {
        return Some(public.join("\n\n"));
    }
    let text = visible_heading(excerpt, &segments);
    let description = normalize(open_graph(root, "og:description")?);
    (!text.is_empty() && text.replace('’', "'") == description.replace('’', "'")).then_some(text)
}

// A publisher may put its public subtitle above the article and a
// promotional card after it. Do not substitute the card for paid prose.
fn paid_preview(doc: &Html, selected: &str) -> Option<String> {
    let root = doc.root_element();
    let segments = HashSet::new();
    // Preserve an explicitly public opening when the rest of the report
    // and a larger subscription offer compete with it.
    let mut openings = root.descendants().filter_map(ElementRef::wrap).filter(|e| {
        named(*e, "free-content")
            && next_element(*e).is_some_and(|next| named(next, "paywalled-content"))
            && std::iter::once(*e)
                .chain(e.ancestors().filter_map(ElementRef::wrap))
                .all(|v| !hidden(v, true, &segments, false, false) && !access_marker(v))
    });
    if let Some(opening) = openings.next() {
        if openings.next().is_none()
            && opening.child_elements().any(|e| e.value().name() == "p")
            && opening
                .child_elements()
                .all(|e| matches!(e.value().name(), "h2" | "p"))
            && opening
                .descendants()
                .filter_map(ElementRef::wrap)
                .all(|e| !hidden(e, true, &segments, false, false) && !access_marker(e))
        {
            let text = opening
                .child_elements()
                .map(|e| visible_heading(e, &segments))
                .collect::<Vec<_>>()
                .join("\n\n");
            if text.chars().nth(49).is_some() && !selected.contains(&text) {
                return Some(text);
            }
        }
    }
    let description = open_graph(root, "og:description")?.trim();
    let part = root.descendants().filter_map(ElementRef::wrap).find(|e| {
        has_itemprop(*e, "hasPart")
            && e.child_elements().any(explicit_denial)
            && e.child_elements().any(|child| {
                has_itemprop(child, "cssSelector")
                    && child.attr("content") == Some(".paywalled-content")
            })
    })?;
    let scope = part
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| matches!(e.value().name(), "main" | "body"))?;
    let mut stories = scope
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "article");
    let story = stories.next()?;
    if stories.next().is_some()
        || !story
            .child_elements()
            .any(|c| named(c, "paywalled-content"))
    {
        return None;
    }
    if !selected.is_empty()
        && story
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| e.value().name() == "p")
            .any(|p| {
                let text = normalize(&p.text().collect::<String>());
                !text.is_empty() && selected.contains(&text)
            })
    {
        return None;
    }
    scope
        .descendants()
        .filter_map(ElementRef::wrap)
        .find_map(|e| {
            if e.value().name() != "h2"
                || !e.value().classes().any(|c| c.ends_with("__subtitle"))
                || std::iter::once(e)
                    .chain(e.ancestors().filter_map(ElementRef::wrap))
                    .any(|v| hidden(v, true, &segments, false, false) || access_marker(v))
            {
                return None;
            }
            let text = visible_heading(e, &segments);
            (text == description).then_some(text)
        })
}

// Only replace text accounted for by the adjacent notice. The description
// corroborates the lead, but never supplies words absent from the public DOM.
fn public_lead(doc: &Html, article: &Article) -> Option<String> {
    let desc = normalize(open_graph(doc.root_element(), "og:description")?);
    let short = desc.chars().nth(49).is_none();
    if short && (desc.chars().nth(19).is_none() || article.text.is_empty()) {
        return None;
    }
    let empty = HashSet::new();
    let public = |e: ElementRef| {
        !hidden(e, true, &empty, false, false)
            && !access_marker(e)
            && !id_or_class(e)
                .flat_map(str::split_ascii_whitespace)
                .any(|v| v != "non-paywall" && RESTRICTED.is_match(v))
    };
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
    {
        if article.text.is_empty() && e.value().name() == "noscript" {
            if article.title.is_empty()
                || e.value().attrs().next().is_some()
                || !e.ancestors().filter_map(ElementRef::wrap).all(public)
            {
                continue;
            }
            let fragment = Html::parse_fragment(&e.text().collect::<String>());
            for h in fragment
                .root_element()
                .descendants()
                .filter_map(ElementRef::wrap)
            {
                if h.value().name() == "h1"
                    && normalize(&h.text().collect::<String>()) == article.title
                    && h.descendants().filter_map(ElementRef::wrap).all(public)
                    && h.ancestors().filter_map(ElementRef::wrap).all(public)
                    && next_element(h).is_some_and(|p| {
                        p.value().name() == "p"
                            && public(p)
                            && p.child_elements().next().is_none()
                            && normalize(&p.text().collect::<String>()) == desc
                    })
                {
                    return Some(desc);
                }
            }
        }
        if e.value().name() == "article"
            && e.child_elements().any(|c| named(c, "contentPremium"))
            && e.ancestors().filter_map(ElementRef::wrap).all(public)
            && public(e)
        {
            let mut body = article.text.clone();
            if !body.starts_with(&desc) {
                if let Some(lead) = e.prev_siblings().find_map(ElementRef::wrap).filter(|c| {
                    c.value().name() == "p"
                        && public(*c)
                        && c.child_elements().next().is_none()
                        && c.value().classes().any(|v| v.ends_with("-lead-text"))
                        && normalize(&c.text().collect::<String>()) == desc
                }) {
                    body = normalize(&lead.text().collect::<String>());
                } else {
                    continue;
                }
            }
            for p in e
                .child_elements()
                .take_while(|c| !named(*c, "contentPremium"))
            {
                if p.value().classes().any(|c| c.ends_with("-body-text"))
                    && public(p)
                    && p.descendants().filter_map(ElementRef::wrap).all(public)
                {
                    let line = normalize(&p.text().collect::<String>());
                    if !body.contains(&line) {
                        body.push_str("\n\n");
                        body.push_str(&line);
                    }
                }
            }
            if body != article.text && (article.text.is_empty() || body.contains(&article.text)) {
                return Some(body);
            }
        }
        if named(e, "newsBox")
            && public(e)
            && e.ancestors().filter_map(ElementRef::wrap).all(public)
        {
            let mut parts = Vec::new();
            let mut line = String::new();
            for node in e.children() {
                if let Some(s) = node.value().as_text() {
                    line.push_str(s);
                } else if let Some(child) = ElementRef::wrap(node) {
                    if child.value().name() == "a" && public(child) && !line.trim().is_empty() {
                        line.push_str(&visible_heading(child, &empty));
                    } else {
                        if !line.trim().is_empty() {
                            parts.push(normalize(&line));
                        }
                        line.clear();
                    }
                }
            }
            if !line.trim().is_empty() {
                parts.push(normalize(&line));
            }
            if parts.len() >= 2
                && desc.strip_suffix("...").is_some_and(|prefix| {
                    prefix.chars().nth(49).is_some() && parts[0].starts_with(prefix)
                })
                && e.child_elements().any(|c| c.value().name() == "br")
            {
                if let Some(source) = e.child_elements().find(|c| {
                    c.value().name() == "p" && public(*c) && c.child_elements().next().is_none()
                }) {
                    let credit = normalize(&source.text().collect::<String>());
                    if credit.len() < 90 && credit.contains(':') {
                        parts.push(credit);
                        return Some(parts.join("\n\n"));
                    }
                }
            }
        }
        let explicit = named(e, "non-paywall");
        let block = e.value().name() == "div"
            && named(e, "block")
            && e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| p.attr("id") == Some("entry"));
        if !(explicit || block || e.value().name() == "p") || e.child_elements().next().is_some() {
            continue;
        }
        let lead = normalize(&e.text().collect::<String>());
        if lead == desc
            && lead.ends_with('…')
            && e.value().name() == "p"
            && public(e)
            && e.ancestors().filter_map(ElementRef::wrap).all(public)
            && next_element(e).is_some_and(|n| {
                named(n, "guestNotice")
                    && n.descendants()
                        .filter_map(ElementRef::wrap)
                        .any(|a| a.attr("href").is_some_and(|v| v.contains("/login/")))
            })
            && !e
                .ancestors()
                .filter_map(ElementRef::wrap)
                .find(|parent| parent.value().name() == "article")
                .is_some_and(|parent| {
                    parent.descendants().filter_map(ElementRef::wrap).any(|p| {
                        p != e
                            && p.value().name() == "p"
                            && public(p)
                            && !p
                                .ancestors()
                                .filter_map(ElementRef::wrap)
                                .any(|v| named(v, "guestNotice"))
                            && normalize(&p.text().collect::<String>())
                                .chars()
                                .nth(39)
                                .is_some()
                    })
                })
        {
            return Some(lead);
        }
        let notice = if lead == desc && !article.text.is_empty() && e.value().name() == "p" {
            e.ancestors()
                .filter_map(ElementRef::wrap)
                .take(2)
                .find_map(|a| {
                    next_element(a).filter(|n| {
                        n.value().name() == "section"
                            && n.value().attrs().any(|(key, value)| {
                                key.ends_with("-trackable") && value == "paywall"
                            })
                    })
                })
        } else if !short && explicit && lead == desc {
            next_element(e).filter(|n| id_or_class(*n).any(|v| v.ends_with("disclaimer")))
        } else if !article.text.is_empty()
            && lead.ends_with("...")
            && desc.split_once("...").is_some_and(|(prefix, _)| {
                prefix.chars().nth(49).is_some() && lead.starts_with(prefix)
            })
        {
            if block {
                next_element(e).filter(|n| {
                    n.descendants().filter_map(ElementRef::wrap).any(|a| {
                        a.value().name() == "a"
                            && a.attr("href").is_some_and(|url| url.contains("/login/"))
                    })
                })
            } else {
                e.ancestors()
                    .filter_map(ElementRef::wrap)
                    .take(2)
                    .find_map(|a| next_element(a).filter(|n| n.attr("data-nosnippet").is_some()))
            }
        } else {
            None
        };
        if let Some(n) = notice {
            let prompt = if block {
                normalize(&n.text().collect::<Vec<_>>().join(" "))
            } else {
                normalize(&n.text().collect::<String>())
            };
            if public(e)
                && e.ancestors().filter_map(ElementRef::wrap).all(public)
                && article
                    .text
                    .lines()
                    .all(|line| line == lead || prompt.contains(line))
            {
                return Some(lead);
            }
        }
    }
    None
}

// A JSON string may decode into a second DOM with its own access
// markers. Check that DOM too, without following any further payloads.
// The consumer accepts undated articles. A verified old release must not
// bypass its date filter just because the text was stored in page data.
fn fill_publication(article: &mut Article, published: String) {
    if !article.text.is_empty() && article.publish_date.is_none() {
        article.publish_date = date::resolve("", std::slice::from_ref(&published));
        article.dates.push(published);
    }
}

fn public_body(content: &str, language: &str) -> String {
    let body = Html::parse_document(&format!("<article>{content}</article>"));
    if recovery_locked(&body, content) || embedded_restricted(&body, content) {
        return String::new();
    }
    parse_document(&body, "", language, &HashSet::new(), false).text
}

// A public first-page preview may itself link to page one. Keep the
// paragraph only if the route and a substantial description both agree.
fn linked_preview(doc: &Html, url: &str) -> Option<String> {
    let path = url
        .split_once("://")?
        .1
        .split_once('/')?
        .1
        .split(['?', '#'])
        .next()?;
    if path.is_empty() {
        return None;
    }
    let desc = normalize(open_graph(doc.root_element(), "og:description")?);
    let prefix = desc.trim_end_matches(['…', '.']);
    prefix.chars().nth(49)?;
    let empty = HashSet::new();
    let mut previews = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|a| {
            a.value().name() == "a"
                && a.attr("href")
                    .and_then(|s| s.strip_prefix('/'))
                    .and_then(|s| s.strip_suffix("?page=1"))
                    == Some(path)
        })
        .filter_map(|a| {
            let p = a.child_elements().next()?;
            if p.value().name() != "p"
                || p.child_elements()
                    .filter(|c| c.value().name() == "br")
                    .nth(1)
                    .is_none()
            {
                return None;
            }
            let mut article = false;
            for node in std::iter::once(p).chain(p.ancestors().filter_map(ElementRef::wrap)) {
                if hidden(node, true, &empty, false, false)
                    || matches!(node.value().name(), "aside" | "footer")
                {
                    return None;
                }
                article |= node.value().name() == "article";
            }
            let text = visible_heading(p, &empty);
            (article && text.starts_with(prefix)).then_some(text)
        });
    let preview = previews.next()?;
    previews.next().is_none().then_some(preview)
}

fn caption_story(doc: &Html, current: &str) -> Option<String> {
    let mut headings = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "h1");
    let heading = headings.next()?;
    if headings.any(|e| !named(heading, "b-headline") || named(e, "b-headline")) {
        return None;
    }
    let title = visible_heading(heading, &HashSet::new());
    let body = structured_body(doc, &title)?;
    let mut lines = current.lines().filter(|s| !s.is_empty());
    let caption = lines.next_back()?;
    if lines.any(|s| !s.starts_with("Published:")) {
        return None;
    }
    doc.root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .any(|e| {
            (e.value().name() == "figcaption"
                || e.value().classes().any(|c| c.ends_with("__caption")))
                && normalize(&e.text().collect::<String>()) == caption
        })
        .then_some(body)
}

// Angular transfer state can contain many cards beside one complete
// editor payload. Require a unique matching title and explicit free status.
fn angular_story(doc: &Html, title: &str) -> Option<String> {
    let mut found = None;
    for node in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| {
            e.value().name() == "script"
                && e.attr("id") == Some("ng-state")
                && e.attr("type") == Some("application/json")
                && e.attr("src").is_none()
                && !e
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|p| p.value().name() == "template")
        })
    {
        let raw = node.text().next().filter(|s| s.len() <= 2 * 1024 * 1024)?;
        let state: serde_json::Value = serde_json::from_str(raw).ok()?;
        for response in state.as_object()?.values() {
            let item = &response["b"]["data"];
            if item["title"].as_str() != Some(title) {
                continue;
            }
            if found.is_some() || item["isPaywalled"] != false {
                return None;
            }
            let mut body = String::new();
            for block in item["body"].as_array()? {
                if block["type"] != "Basic.Wysiwyg.Wysiwyg" {
                    continue;
                }
                for part in block["details"].as_array()? {
                    if part["key"] == "text" {
                        body.push_str(part["value"].as_str()?);
                    }
                }
            }
            found = Some(body);
        }
    }
    found
}

// Product comparisons can put specification rows inside collapsed panels.
// Match the ordered column labels against the headline before accepting rows.
// Keep empty cells in place so a value cannot shift to the wrong model.
fn comparison_rows(doc: &Html, title: &str) -> Option<String> {
    let models: Vec<_> = title.split(" vs ").collect();
    if models.len() < 2 || models.contains(&"") {
        return None;
    }
    let empty = HashSet::new();
    let visible = |e: ElementRef| !hidden(e, true, &empty, false, false);
    let nodes = || {
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
    };
    let columns = nodes()
        .filter(|e| e.value().name() == "tr")
        .find_map(|row| {
            let labels: Vec<_> = row
                .child_elements()
                .filter(|e| e.value().name() == "th")
                .map(|e| visible_heading(e, &empty))
                .collect();
            (visible(row)
                && labels.len() == models.len() + 1
                && labels[1..]
                    .iter()
                    .zip(&models)
                    .all(|(label, model)| !label.is_empty() && model.contains(label))
                && row.ancestors().filter_map(ElementRef::wrap).all(visible))
            .then_some(labels)
        })?;
    let mut rows = vec![columns.join(" | ")];
    for panel in nodes().filter(|e| {
        e.value().name() == "div"
            && e.attr("aria-hidden")
                .is_some_and(|v| v.eq_ignore_ascii_case("true"))
            && e.attr("inert").is_some()
            && e.attr("hidden").is_none()
            && !e.attr("style").is_some_and(inline_hidden_style)
    }) {
        let Some(item) = panel
            .parent()
            .and_then(ElementRef::wrap)
            .filter(|e| e.value().name() == "li")
        else {
            continue;
        };
        let Some(control) = panel.prev_siblings().find_map(ElementRef::wrap) else {
            continue;
        };
        let toggle = control.value().name() == "button"
            || visible(control)
                && control
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|e| e.value().name() == "svg" && e.attr("role") == Some("img"));
        if !toggle
            || control.attr("hidden").is_some()
            || control.attr("aria-hidden") == Some("true")
            || visible_heading(control, &empty).is_empty()
            || !visible(item)
            || !item.ancestors().filter_map(ElementRef::wrap).all(visible)
        {
            continue;
        }
        for row in panel
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| {
                e.value().name() == "tr"
                    && visible(*e)
                    && e.ancestors()
                        .take_while(|a| a.id() != panel.id())
                        .filter_map(ElementRef::wrap)
                        .all(visible)
            })
        {
            let mut cells: Vec<_> = row
                .child_elements()
                .filter(|e| matches!(e.value().name(), "td" | "th"))
                .map(|e| {
                    if visible(e) {
                        visible_heading(e, &empty)
                    } else {
                        String::new()
                    }
                })
                .collect();
            if cells.len() == columns.len() + 1 && cells.last().is_some_and(String::is_empty) {
                cells.pop();
            }
            if cells.len() == columns.len()
                && !cells[0].is_empty()
                && cells[1..].iter().any(|s| !s.is_empty())
            {
                rows.push(cells.join(" | "));
            }
        }
    }
    (rows.len() > 2).then(|| rows.join("\n\n"))
}

// A word in a headline, stylesheet or disabled feature flag is insufficient
// to identify a paywall. Reject access declarations and actual containers.
fn access_denied(html: &str) -> bool {
    static DENIED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)\b(?:isAccessibleForFree[\\'"]*\s*[:=]\s*[\\'"]*(?:false|0)|(?:is)?premium(?:content)?[\\'"]*\s*[:=]\s*[\\'"]*(?:true|1)|(?:has|is)paywall[\\'"]*\s*[:=]\s*[\\'"]*(?:true|1))\b"#).unwrap()
    });
    DENIED.is_match(html)
}

fn embedded_restricted(doc: &Html, html: &str) -> bool {
    access_denied(html)
        || (RESTRICTED.is_match(html)
            && doc
                .root_element()
                .descendants()
                .filter_map(ElementRef::wrap)
                .any(|e| id_or_class(e).any(|value| RESTRICTED.is_match(value))))
}

fn denied_access(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "paid"
            | "locked"
            | "subscriber"
            | "subscribers"
            | "premium"
            | "restricted"
            | "members"
            | "subscriber-only"
            | "subscription-only"
            | "members-only"
            | "private"
    )
}

fn explicit_denial(e: ElementRef) -> bool {
    e.attr("data-access").is_some_and(denied_access)
        || (e.value().name() == "meta"
            && e.attr("name") == Some("access")
            && e.attr("content").is_some_and(denied_access))
        || (e
            .attr("itemprop")
            .is_some_and(|p| p.eq_ignore_ascii_case("isAccessibleForFree"))
            && e.attr("content")
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("false") || v.trim() == "0"))
}
fn access_marker(e: ElementRef) -> bool {
    explicit_denial(e)
        || e.value()
            .classes()
            .any(|c| c == "locked" || c.ends_with("-locked") || c.ends_with("_locked"))
}

// Lock declarations can occur in plain JSON or escaped React payloads.
static LOCKED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b(?:(?:isLocked|locked|isPaid|requiresSubscription|isPaywalled)[\\'"]*\s*:\s*[\\'"]*(?:true|1)|accessLevel[\\'"]*\s*:\s*[\\'"]*(?:paid|locked|subscribers?|restricted|premium|members?))\b"#).unwrap()
});
fn script_denies_access(e: ElementRef) -> bool {
    e.value().name() == "script" && e.text().any(|s| access_denied(s) || LOCKED.is_match(s))
}

fn recovery_locked(doc: &Html, html: &str) -> bool {
    (LOCKED.is_match(html) && !stream::only_listing_locks(doc, html, &LOCKED))
        || doc
            .root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(access_marker)
}

fn visible_heading(e: ElementRef, segments: &HashSet<&str>) -> String {
    filtered_text(e, |child| hidden(child, true, segments, false, false))
}

fn filtered_text(e: ElementRef, excluded: impl Fn(ElementRef) -> bool) -> String {
    let mut text = String::new();
    let mut skip = None;
    for edge in e.traverse() {
        match edge {
            Edge::Close(n) if skip == Some(n.id()) => skip = None,
            Edge::Open(n) if skip.is_none() => {
                if let Some(t) = n.value().as_text() {
                    text.push_str(t);
                } else if n.id() != e.id() && ElementRef::wrap(n).is_some_and(&excluded) {
                    skip = Some(n.id());
                }
            }
            _ => {}
        }
    }
    normalize(&text)
}

// Only discard a generic photo label when the entire selection is its
// caption and a separate source element accounts for the rest of the text.
fn placeholder_credit(doc: &Html, text: &str) -> bool {
    if text.len() > 256 || text.contains('\n') {
        return false;
    }
    if text.starts_with('©') {
        return doc.root_element().descendent_elements().any(|e| {
            e.value().name() == "figcaption"
                && has_itemprop(e, "creditText")
                && normalize(&e.text().collect::<String>()) == text
        });
    }
    let Some((label, credit)) = text.split_once('|') else {
        return false;
    };
    if !matches!(
        label.trim(),
        "Ilustrační foto" | "Ilustračné foto" | "File photo" | "Stock photo"
    ) || credit.trim().is_empty()
    {
        return false;
    }
    doc.root_element().descendent_elements().any(|caption| {
        caption.value().name() == "figcaption"
            && caption
                .parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| p.value().name() == "figure")
            && caption.child_elements().any(|e| {
                e.value()
                    .classes()
                    .any(|c| c.ends_with("-source") || matches!(c, "source" | "credit"))
                    && normalize(&e.text().collect::<String>()) == credit.trim()
            })
            && normalize(&caption.text().collect::<String>()) == text
    })
}

fn breadcrumb_only(doc: &Html, text: &str) -> bool {
    if text.len() > 512 || text.matches('›').nth(1).is_none() {
        return false;
    }
    doc.root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .any(|e| {
            e.value().name() == "span"
                && e.text().next().is_some_and(|v| v.trim() == "›")
                && e.parent().and_then(ElementRef::wrap).is_some_and(|trail| {
                    trail
                        .child_elements()
                        .filter(|c| c.value().name() == "a")
                        .nth(1)
                        .is_some()
                        && normalize(&trail.text().collect::<String>()) == text
                })
        })
}

// Apply after every fallback. Returning a challenge as a story suppresses
// the caller's retries, even when the publisher wraps it in <article>.
fn comment_notice(text: &str) -> bool {
    text.starts_with("请遵守《互联网电子公告服务管理规定》")
        && text.ends_with("评论内容只代表网友个人观点，与本网站立场无关。")
}

// Loading labels are translated, and an ellipsis alone can be a headline.
// Only reject the label when the main pane contains nothing else.
fn loading_screen(doc: &Html, text: &str) -> bool {
    let mut panes = doc
        .root_element()
        .descendent_elements()
        .filter(|e| e.value().name() == "main");
    let Some(main) = panes.next() else {
        return false;
    };
    panes.next().is_none()
        && main.descendent_elements().any(|node| {
            node.value().classes().any(|c| {
                c.ends_with("-spinner")
                    && c.split('-')
                        .any(|part| matches!(part, "state" | "loading" | "status"))
            }) && !node
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|e| e.value().name() == "article" || article_body(e))
                && !unrelated_detail(node)
                && node.text().all(|s| s.trim().is_empty())
                && next_element(node).is_some_and(|label| {
                    heading_tag(label.value().name())
                        && !unrelated_detail(label)
                        && normalize(&label.text().collect::<String>()) == text
                })
        })
        && normalize(&main.text().collect::<String>()) == text
}

// Preserve the caller's retry for a failed download masquerading as prose.
// Require pervasive decoding damage and binary controls together. Ordinary
// replacement characters in multilingual reporting are harmless.
fn unusable_response(text: &str) -> bool {
    if text.starts_with("Too Many Requests") {
        let words: Vec<_> = text.split_whitespace().take(8).collect();
        return matches!(words.as_slice(), ["Too","Many","Requests","client_ip:",ip,"request_id:",id]
            if ip.parse::<std::net::IpAddr>().is_ok() && id.bytes().all(|c| c.is_ascii_digit()));
    }
    if !text.contains(char::REPLACEMENT_CHARACTER) {
        return false;
    }
    let mut replacements = 0usize;
    let mut controls = 0usize;
    let mut total = 0usize;
    for c in text.chars() {
        total += 1;
        replacements += usize::from(c == char::REPLACEMENT_CHARACTER);
        controls += usize::from(c.is_control() && !c.is_whitespace());
    }
    replacements >= 32 && replacements > total / 5 && controls > total / 50
}

// The caller retries an empty body. Never reject a story because it contains
// a notice. Every paragraph in the selected text must itself be a notice.
fn notice_only(text: &str) -> bool {
    if text.is_empty() || text.len() > 512 {
        return false;
    }
    static NOTICE: LazyLock<Regex> = LazyLock::new(|| {
        // Require a complete request or disclaimer, including its ending.
        // A feed's language setting can differ from the actual page.
        const SIGNUP: &str = concat!(
            r"(?:sign up (?:for|to(?: receive)?)|subscribe to|get|join) (?:our |the )?(?:free )?(?:daily |weekly |email )?newsletters?",
            r"(?: to (?:get|receive) (?:the latest (?:market )?news(?: delivered (?:straight )?to your inbox)?|(?:exclusive )?(?:discounts|offers)(?: and [\p{L} ]{1,40})?))?",
            r"|subscribe to receive (?:these )?updates in your inbox(?: every morning)?",
            r"|(?:subscribe|sign up) now",
            r"|(?:please )?(?:log in|sign in|subscribe|register) to (?:continue reading|read)(?: (?:this|the) (?:article|story))?(?: on our (?:site|website))?",
            r"|(?:you can )?register for a (?:free )?account(?: using the email address you used to subscribe)?",
            r"|abonnieren sie unsere (?:IT-)?newsletter(?: und verpassen sie keine aktuellen nachrichten(?: aus der branche)?)?",
            r"|abonnez-vous à notre newsletter",
            r"|suscríbete a nuestro boletín(?: gratuito)?(?: para recibir las últimas noticias(?: de los mercados)?(?: en tu correo electrónico)?)?",
            r"|assine nossa newsletter(?: gratuita)?(?: e receba as principais notícias(?: do mercado)?(?: no seu e-mail)?)?",
            r"|(?:無料の)?メールマガジンに登録(?:する|して、(?:毎朝)?最新の(?:金融市場)?ニュースを受け取りましょう)",
            r"|(?:무료 )?뉴스레터를 구독(?:하세요|하고 (?:매일 아침 )?최신 (?:금융 시장 )?소식을 이메일로 받아보세요)",
            r"|订阅我们的(?:免费)?(?:电子报|新闻简报)(?:，(?:每天早晨)?在您的邮箱中接收最新的(?:金融市场)?资讯)?",
        );
        const PURPOSE: &str = concat!(
            r"(?:(?:this (?:article|information|material)|the content|all information provided) is (?:(?:intended|provided) )?)?",
            r"for (?:informational|educational) purposes only",
        );
        const ADVICE: &str = r"(?:is not|does not constitute|should not be considered) (?:financial|investment) advice";
        const OPINION: &str = concat!(
            r"nothing in this article constitutes (?:financial|investment) advice",
            r"|the views expressed (?:here |in this article )?are those of the author",
        );
        const TRANSLATIONS: &str = concat!(
            r"(?:esta información se ofrece únicamente con fines informativos y )?no constituye asesoramiento financiero",
            r"|(?:este conteúdo tem caráter exclusivamente informativo e )?não constitui recomendação de investimento",
            r"|(?:본 자료는 정보 제공만을 목적으로 하며 |금융상품에 대한 )?투자 (?:권유나 투자 )?조언을 구성하지 않습니다",
            r"|(?:本資料は情報提供のみを目的としており、)?(?:特定の)?金融商品の売買を推奨するものではありません",
            r"|(?:(?:本文|本资料)仅供参考，)?不构成(?:任何)?投资建议",
        );
        let disclosure = format!(
            r"(?:disclaimer: )?(?:{PURPOSE}(?:(?: and|\. this) {ADVICE})?|this (?:information |article |material )?{ADVICE}|{OPINION})"
        );
        Regex::new(&format!(
            r"(?i)\A(?:{SIGNUP}|you have permission to edit this article|{disclosure}|{TRANSLATIONS})[.!。！]?\z"
        ))
        .unwrap()
    });
    text.split("\n\n")
        .all(|line| standalone_widget(line) || NOTICE.is_match(line))
}

// An entire widget can outrank reporting. Reject only a standalone
// control or unexpanded reading, never a sentence that quotes it.
fn standalone_widget(text: &str) -> bool {
    if text.len() > 256 {
        return false;
    }
    match text.as_bytes().first() {
        Some(b'A') if text.starts_with("Add ") => normalize(text)
            .trim_end_matches('.')
            .strip_suffix(" as your preferred source to see more of our stories on Google")
            .and_then(|s| s.strip_prefix("Add "))
            .is_some_and(|s| {
                s.chars().any(char::is_alphabetic)
                    && s.chars().all(|c| c.is_alphanumeric() || " &-'".contains(c))
            }),
        Some(b'{') if text.starts_with("{{") => {
            let Some((reading, unit)) = text[2..].split_once("}}") else {
                return false;
            };
            matches!(unit.trim(), "°C" | "°F")
                && !reading.trim().is_empty()
                && !reading.contains(['{', '}', '\n'])
        }
        Some(b'L') => {
            let Some(host) = text
                .strip_prefix("Listen to the latest songs")
                .and_then(|tail| tail.trim_start().strip_prefix(", only on "))
            else {
                return false;
            };
            host.contains('.')
                && host.split('.').all(|label| {
                    !label.is_empty()
                        && label
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
        }
        _ => matches!(
            text,
            "התנתקות\n\nהאם אתה רוצה להתנתק?"
                | "האם אתה רוצה להתנתק?"
                | "Note: You will be signed up automatically after adding email"
                | "Note: You will be signed up automatically after adding email."
        ),
    }
}

// A loading grid can fill the output with prices for dummy symbols. Match
// the whole grid, never strip rows from an article or a named security.
fn masked_quotes_only(text: &str) -> bool {
    if !text.starts_with(['+', '-']) || text.matches(" Aaaaaa").nth(2).is_none() {
        return false;
    }
    static GRID: LazyLock<Regex> = LazyLock::new(|| {
        const ROW: &str = r"[+-][0-9][0-9.,]*% [0-9][0-9.,]* [^%\n]{1,128} -?[0-9][0-9.,]*";
        Regex::new(&format!(
            r"\A(?:{ROW}(?: Aa*)+\n\n[0-9][0-9.,]*\n\n){{3,}}{ROW}\z"
        ))
        .unwrap()
    });
    GRID.is_match(text)
}

fn interstitial(text: &str) -> bool {
    if text.is_empty() || text.len() > 512 {
        return false;
    }
    // An unrendered metadata strip can score as prose. Require multiple
    // unresolved fields and allow only short labels between them.
    if text.starts_with("{{") && text.ends_with("}}") {
        static FIELDS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r"\A\{\{[\w.]+\}\}(?:[\s:：]*(?:\p{L}{1,16}\s*[:：]\s*)?\{\{[\w.]+\}\}){2,}\z",
            )
            .unwrap()
        });
        if FIELDS.is_match(text) {
            return true;
        }
    }
    if matches!(
        text.trim_end_matches(['.', '…', '。']),
        "正在进行安全检查，请稍候" | "正在进行安全检测，请稍候"
    ) {
        return true;
    }
    let message = text.trim_end_matches('.');
    let lower = message.to_ascii_lowercase();
    if matches!(
        text.to_ascii_lowercase().as_str(),
        "loading..." | "loading…" | "cargando..." | "cargando…" | "carregando..." | "carregando…"
    ) {
        return true;
    }
    if lower.starts_with("this question is for testing whether") {
        static FORM: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(concat!(
            r"\Athis question is for testing whether you are a human visitor and to prevent automated spam submission\.\s+",
            r"(?:audio is not supported in your browser\.\s+)?what code is in the image\?",
            r"(?:\s+your support id is: [0-9]+)?\z"
        )).unwrap()
        });
        return FORM.is_match(&lower);
    }
    if let Some(host) = lower.strip_prefix("checking your browser before accessing ") {
        let host = host.trim_end();
        if host.contains('.')
            && host.split('.').all(|label| {
                !label.is_empty()
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        {
            return true;
        }
    }
    if lower.starts_with("as you were browsing something about your browser made us think you were a bot.")
        && lower.ends_with("to regain access, please make sure that cookies and javascript are enabled before reloading the page")
    {
        return true;
    }
    let request = lower
        .strip_prefix("please ")
        .unwrap_or(&lower)
        .trim_end_matches('!');
    if ["accept cookies", "enable cookies"].iter().any(|prefix| {
        matches!(
            request.strip_prefix(prefix),
            Some("" | " to continue" | " to continue reading")
        )
    }) {
        return true;
    }
    if matches!(
        lower.strip_prefix("please ").unwrap_or(&lower),
        "enable javascript to continue"
            | "enable js and disable any ad blocker"
            | "enable javascript and disable any ad blocker"
            | "enable javascript and cookies to continue"
            | "sign in to continue"
            | "log in to continue"
            | "subscribe to read this article"
            | "subscribe to unlock this article"
    ) {
        return true;
    }
    matches!(
        lower.as_str(),
        "access denied"
            | "reload to try again, or go back"
            | "one quick check before we take you through. complete the security code below to continue"
            | "get unlimited access to articles from reuters and every other news source on tradingview"
            | "your account has been registered, and you are now logged in.\n\ncheck your email for details"
            | "checking your browser\n\nthis is a one-time security check"
            | "click here if you are not automatically redirected after 5 seconds"
            | "লোড হচ্ছে"
            | "carregando"
            | "carregando conteúdo"
            | "loadingtruth report is loading this page"
            | "please complete the security check"
            | "this page is temporarily unavailable"
            | "this article has expired"
            | "this post does not exist"
            | "there are no comments on this post"
            | "존재 하지 않는 게시물 입니다"
            | "존재하지 않는 게시물입니다"
            | "해당 게시물에 댓글이 없습니다"
            | "この投稿は存在しません。"
            | "veuillez activer javascript pour continuer"
            | "por favor, habilita javascript para continuar"
            | "bitte aktivieren sie javascript, um fortzufahren"
            | "javascriptを有効にしてください。"
            | "请启用javascript以继续。"
            | "por favor, ative o javascript para continuar"
            | "we are verifying your browser. please wait"
            | "sorry, this content is unavailable in your region"
            | "please verify you are human to continue"
            | "verifying that you are not a robot"
            | "checking your browser before accessing the website"
            | "ie 11 is not supported. for an optimal experience visit our site on another browser"
            | "please prove that you are human"
            | "verifying you are human. this may take a few seconds"
            | "the page you are looking for is not found. click here to return to homepage"
            | "您的请求带有不合法参数，已被网站管理员设置拦截！"
    ) || text.starts_with("Please solve this CAPTCHA in order to be granted access to the site ")
        || text.starts_with("Our systems have detected unusual traffic from your computer network. This page checks to see if it's really you")
        || (text.starts_with("正在进行安全检测...") && text.contains("系统正在检测当前网络环境"))
        || comment_notice(text)
        || text.starts_with("Aby czytać nasze artykuły wyłącz AdBlocka/uBlocka")
        || text == "Unduh Kompas.com App untuk berita terkini, akurat, dan tepercaya setiap saat"
        || text == "To view this video please enable JavaScript, and consider upgrading to a web browser that supports HTML5 video"
}

// Advertising skins can wrap a whole page. Recover only a main landmark,
// leaving ad slots, related cards and hidden ancestors subject to normal filtering.
fn branded_main<'a>(doc: &'a Html, html: &str) -> Option<ElementRef<'a>> {
    // Analytics payloads can explicitly mark the page as free.
    let flags = html.replace("&quot;premium&quot;:&quot;free&quot;", "");
    // A linked recommendation can require registration independently of this story.
    // Account for every registration flag and reject all other access markers.
    const REGISTRATION: &str = "&quot;premium&quot;:&quot;registration&quot;";
    let registrations = flags.matches(REGISTRATION).count();
    if RESTRICTED.is_match(&flags.replace(REGISTRATION, "")) {
        return None;
    }
    if registrations > 0
        && registrations
            != doc
                .root_element()
                .descendants()
                .filter_map(ElementRef::wrap)
                .filter(|e| {
                    e.value().name() == "span"
                        && e.attr("data-e-data-layer-trigger-payload-value")
                            .is_some_and(|v| v.contains(r#""premium":"registration""#))
                        && e.ancestors().filter_map(ElementRef::wrap).any(|a| {
                            a.value().name() == "article"
                                && named(a, "e-web-aktualne-articles-card-horizontal")
                                && a.descendants()
                                    .filter_map(ElementRef::wrap)
                                    .any(|p| p.value().name() == "a" && p.attr("href").is_some())
                        })
                })
                .count()
    {
        return None;
    }
    let main = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "main")?;
    let mut shell = false;
    for e in main.ancestors().filter_map(ElementRef::wrap) {
        if hidden(e, false, &HashSet::new(), false, true)
            || matches!(e.value().name(), "aside" | "footer" | "form")
        {
            return None;
        }
        shell |= e.value().classes().any(|name| BRANDING.is_match(name))
            && e.descendants()
                .filter_map(ElementRef::wrap)
                .any(|v| v.value().name() == "h1");
    }
    let prose = main
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "p" && e.text().flat_map(str::chars).nth(79).is_some())
        .nth(1)
        .is_some();
    (shell && prose).then_some(main)
}
// A plugin badge in a comment or ordinary editorial prose can mention
// "premium". Only discount matches accounted for by those exact text nodes.
fn layout_retry_allowed(doc: &Html, html: &str) -> bool {
    let mut mentions = 0;
    for m in RESTRICTED.find_iter(html) {
        if !m.as_str().eq_ignore_ascii_case("premium") {
            return false;
        }
        mentions += 1;
    }
    if mentions == 0 {
        return true;
    }
    doc.tree
        .root()
        .descendants()
        .map(|n| {
            let value = match n.value() {
                Node::Comment(c) if c.contains("Yoast SEO") || c.contains("yoast-seo-") => {
                    c.as_ref()
                }
                Node::Text(t)
                    if n.parent()
                        .and_then(ElementRef::wrap)
                        .is_some_and(|e| matches!(e.value().name(), "p" | "strong" | "em")) =>
                {
                    t.as_ref()
                }
                _ => return 0,
            };
            RESTRICTED
                .find_iter(value)
                .filter(|m| {
                    value[m.end()..].starts_with([' ', '-']) || value[m.end()..].starts_with("s ")
                })
                .count()
        })
        .sum::<usize>()
        == mentions
}

static RESTRICTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        "(?is)paywall|premium|(?:subscriber|member)s?.only|isAccessibleForFree.{1,10}\\s*false",
    )
    .unwrap()
});

// A short CJK caption can identify an action as well as the speaker.
fn compact_photo(e: ElementRef) -> bool {
    // A portrait caption may identify an interviewee by name and position.
    if e.parent().and_then(ElementRef::wrap).is_some_and(|f| {
        f.value().name() == "figure"
            && f.child_elements().any(|p| {
                p.value().name() == "picture"
                    && p.child_elements().any(|img| {
                        img.value().name() == "img"
                            && img.attr("alt").is_some_and(|alt| {
                                (12..40).contains(&alt.chars().count())
                                    && alt.contains(", ")
                                    && e.text().any(|s| s.trim() == alt)
                            })
                    })
            })
    }) {
        return true;
    }
    e.prev_siblings()
        .find_map(ElementRef::wrap)
        .filter(|img| img.value().name() == "img")
        .and_then(|img| img.attr("alt"))
        .is_some_and(|alt| {
            alt.chars().nth(11).is_some()
                && alt.chars().count() < 40
                && alt.contains('。')
                && e.text().any(|s| s.trim() == alt)
        })
}

// Open comparisons put the paragraphs one level below the scoring window.
// The short column labels are essential to attribute the figures correctly.
fn comparison_column(e: ElementRef) -> Option<(ElementRef, ElementRef)> {
    if e.value().name() != "p" {
        return None;
    }
    let cell = e.parent().and_then(ElementRef::wrap)?;
    let columns = cell.parent().and_then(ElementRef::wrap)?;
    let panel = columns.parent().and_then(ElementRef::wrap)?;
    if panel.value().name() != "details" || panel.attr("open").is_none() {
        return None;
    }
    let summary = panel.child_elements().next()?;
    let label = cell.child_elements().next()?;
    let empty = HashSet::new();
    (summary.value().name() == "summary"
        && label.value().name() == "div"
        && columns
            .child_elements()
            .filter(|c| {
                c.value().name() == "div" && c.child_elements().any(|p| p.value().name() == "p")
            })
            .nth(1)
            .is_some()
        && !hidden(summary, true, &empty, false, false)
        && !hidden(label, true, &empty, false, false))
    .then_some((summary, label))
}

// Accessible labels on a segmented chart pair quantities with categories.
// Require both a matching section title and numeric labels on the bars.
fn expanded_fact(heading: ElementRef) -> Option<String> {
    let fact = next_element(heading)?;
    if !named(fact, "fact") {
        return None;
    }
    let panel = heading.parent()?.parent().and_then(ElementRef::wrap)?;
    if !named(panel, "factbox") || !named(panel, "state-expanded-desktop") {
        return None;
    }
    let mut children = fact.child_elements();
    let p = children.next()?;
    let empty = HashSet::new();
    if children.next().is_some()
        || p.value().name() != "p"
        || fact.descendent_elements().any(|e| {
            !matches!(
                e.value().name(),
                "div" | "p" | "strong" | "em" | "span" | "b" | "i"
            ) || hidden_control(e)
                || hidden(e, true, &empty, false, false)
                || access_marker(e)
        })
    {
        return None;
    }
    let note = visible_heading(p, &empty);
    (!note.is_empty()).then_some(note)
}

fn segmented_chart(e: ElementRef) -> Option<String> {
    let section = e.parent().and_then(ElementRef::wrap)?;
    if section.value().name() != "section" || section.attr("aria-labelledby")? != e.attr("id")? {
        return None;
    }
    let empty = HashSet::new();
    let bar = section.child_elements().find(|d| {
        d.value().name() == "div"
            && d.attr("aria-label").is_some()
            && !hidden(*d, true, &empty, false, false)
            && d.child_elements().any(|c| c.value().name() == "label")
    })?;
    let labels = section
        .child_elements()
        .filter(|c| {
            c.value().name() == "input"
                && c.attr("type") == Some("radio")
                && !hidden(*c, true, &empty, false, false)
        })
        .filter_map(|c| {
            let label = c.attr("aria-label")?;
            let id = c.attr("id")?;
            let value = bar
                .child_elements()
                .find(|v| {
                    v.attr("for") == Some(id)
                        && v.attr("hidden").is_none()
                        && v.attr("aria-hidden") != Some("true")
                        && !v.attr("style").is_some_and(inline_hidden_style)
                })?
                .text()
                .next()?
                .trim()
                .trim_end_matches(char::is_alphabetic);
            (label.contains(':')
                && value.starts_with(|c: char| c.is_ascii_digit())
                && label.contains(value))
            .then_some(label)
        })
        .collect::<Vec<_>>();
    (labels.len() >= 2).then(|| labels.join("\n\n"))
}

// CSS chart cells and blank-line-separated editor rows may be too short
// to score. Keep them only as context between scored passages.
// Some charts use a paragraph heading above rows of labelled numbers.
fn chart_heading(e: ElementRef) -> bool {
    let Some(first) = e.child_elements().next() else {
        return false;
    };
    first.value().name() == "figcaption"
        || first.value().name()=="strong" && e.child_elements().any(|n|n.value().name()=="figcaption")
            && e.child_elements().filter(|n|n.value().name()=="div" && n.descendants().filter_map(ElementRef::wrap).take(12).any(|v|v.value().name()=="span" && v.text().any(|t|t.bytes().any(|b|b.is_ascii_digit())))).nth(1).is_some()
        || (first.value().name()=="div" && e.child_elements().any(|c|c.value().name()=="figcaption")
            && e.child_elements().filter(|r|r.value().name()=="div" && r.child_elements().next().is_some_and(|label|
                label.value().name()=="div" && label.text().next().is_some_and(|s|s.trim().trim_end_matches('*').parse::<u16>().is_ok_and(|y| (1900..=2200).contains(&y))))
                && r.child_elements().nth(1).is_some()).nth(1).is_some())
        // A shared plot wrapper can contain one labelled div per bar,
        // with the number beside the label or inside a nested block.
        || (first.value().name() == "strong"
            && e.child_elements().any(|plot| {
                plot.value().name() == "div"
                    && plot
                        .child_elements()
                        .filter(|row| {
                            row.value().name() == "div"
                                && row.child_elements().any(|c| c.value().name() == "strong")
                                && row.text().take(8).any(|t| t.bytes().any(|c| c.is_ascii_digit()))
                        })
                        .nth(1)
                        .is_some()
            }))
        || (first.value().name() == "p"
            && e.child_elements()
                .filter(|d| {
                    d.value().name() == "div"
                        && d.descendants()
                            .filter_map(ElementRef::wrap)
                            .take(12)
                            .any(|n| {
                                n.value().name() == "strong"
                                    && n.text().any(|s| s.bytes().any(|c| c.is_ascii_digit()))
                            })
                })
                .nth(1)
                .is_some())
}

// A visual score can have a separate text label beneath the meter.
fn percentage_label(e: ElementRef) -> bool {
    e.parent()
        .and_then(ElementRef::wrap)
        .and_then(|meter| meter.attr("data-percentage"))
        .is_some_and(|value| {
            value.parse::<u8>().is_ok_and(|n| n <= 100)
                && e.text().collect::<String>().trim().strip_suffix('%') == Some(value)
        })
}

// A unit and its exclusions can sit above the scrollable table.
fn table_note(e: ElementRef) -> bool {
    e.child_elements().take(4).any(|c| {
        c.value().name() == "span"
            && c.text()
                .take(2)
                .any(|t| t.contains('：') && t.contains('（'))
    }) && next_element(e).is_some_and(|n| {
        n.descendants()
            .filter_map(ElementRef::wrap)
            .take(4)
            .any(|a| a.value().name() == "table")
    })
}

// Short descriptions in comparison cards and rows only support the
// surrounding story. Match the component stem to its enclosing block.
fn comparison_detail(e: ElementRef) -> bool {
    e.value().classes().any(|class| {
        let Some(stem) = class
            .strip_suffix("-card-desc")
            .or_else(|| class.strip_suffix("-body"))
        else {
            return false;
        };
        let suffix = if class.ends_with("-body") {
            "-row"
        } else {
            "-card"
        };
        e.parent().and_then(ElementRef::wrap).is_some_and(|p| {
            p.value()
                .classes()
                .any(|name| name.strip_suffix(suffix) == Some(stem))
        })
    })
}

fn visible_rows<'a>(
    anchor: ElementRef<'a>,
    mut region: Vec<ElementRef<'a>>,
    layout: &layout_recovery::Page,
) -> bool {
    region.extend(anchor.ancestors().filter_map(ElementRef::wrap));
    layout.agrees("access", false, |v| matches!(v, "public" | "free"))
        && !region.iter().any(|e| {
            collections_report::disputed_widget(*e, layout.url) || story_focus::ambiguous_inline(*e)
        })
        && !owner_layout::styled_edit(layout.doc.root_element(), &region)
}

// A serialized object used as a map key describes a query. Real
// access flags, including encoded values, still veto the visible list.
fn list_denied(script: &str) -> bool {
    static OBJECT_KEY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"[{,]\s*"\{(?:[^"\\{}]|\\")+\}"\s*:\s*\{"#).unwrap());
    LOCKED.is_match(script)
        || access_denied(script) && access_denied(&OBJECT_KEY.replace_all(script, " "))
}

fn blank_row(e: ElementRef) -> bool {
    e.value().name() == "div"
        && e.first_child()
            .and_then(ElementRef::wrap)
            .is_some_and(|v| v.value().name() == "br" && v.next_sibling().is_none())
}

// Some editors use unmarked divs as list entries and a div containing
// just a break as the separator. Follow only the run introduced by a colon.
fn spaced_item(
    e: ElementRef,
    prior: Option<&Passage>,
    next: &mut Option<NodeId>,
    layout: &layout_recovery::Page,
) -> bool {
    if e.value().attrs().next().is_some() || e.child_elements().next().is_some() {
        return false;
    }
    if *next != Some(e.id())
        && !prior.is_some_and(|p| {
            p.score > 0
                && p.unlinked
                && p.text.trim_end().ends_with([':', '：'])
                && e.parent().is_some_and(|n| n.id() == p.id)
                && e.prev_siblings()
                    .find_map(ElementRef::wrap)
                    .is_some_and(|v| v.value().name() == "br")
        })
    {
        return false;
    }
    fn adjacent(e: ElementRef) -> Option<ElementRef> {
        e.next_siblings()
            .find(|n| {
                n.value().is_element() || n.value().as_text().is_some_and(|s| !s.trim().is_empty())
            })
            .and_then(ElementRef::wrap)
    }
    let Some(blank) = adjacent(e).filter(|n| blank_row(*n) && n.value().attrs().next().is_none())
    else {
        return false;
    };
    // Check the surrounding column and the entire run once, before
    // carrying context across its separators.
    if *next != Some(e.id()) {
        let region = std::iter::once(e)
            .chain(e.next_siblings().filter_map(ElementRef::wrap))
            .take_while(|n| n.value().name() == "div" && n.value().attrs().next().is_none())
            .collect();
        if !layout.permits_recovery() || !visible_rows(e, region, layout) {
            return false;
        }
    }
    *next = adjacent(blank).map(|n| n.id());
    true
}

// A series of flat blocks can be a list without list markup. Keep them
// as supporting text, without giving them a vote in article selection.
fn article_row(e: ElementRef) -> bool {
    let div = |node: ElementRef| node.value().name() == "div";
    div(e)
        && ["data-story-url", "data-article-url", "data-post-url"]
            .iter()
            .all(|key| e.attr(key).is_none())
        && e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.value().name() == "article" || article_body(p))
        && (e
            .prev_siblings()
            .find_map(ElementRef::wrap)
            .is_some_and(div)
            || next_element(e).is_some_and(div))
        && !unrelated_detail(e)
        && !named(e, "sidebar")
        && e.descendants()
            .skip(1)
            .filter_map(ElementRef::wrap)
            .all(|child| {
                matches!(
                    child.value().name(),
                    "span" | "strong" | "b" | "i" | "em" | "small" | "br" | "sup" | "sub"
                )
            })
}

fn short_layout_cell(e: ElementRef) -> bool {
    // A formatting div should not erase a short list entry or definition pair.
    if e.parent()
        .and_then(ElementRef::wrap)
        .is_some_and(|p| match p.value().name() {
            "li" => p.child_elements().nth(1).is_none(),
            "dl" => e
                .child_elements()
                .map(|c| c.value().name())
                .eq(["dt", "dd"]),
            _ => false,
        })
    {
        return true;
    }
    if e.attr("style")
        .is_some_and(|s| s.contains("inline-block") && s.contains("width") && s.contains('%'))
    {
        return true;
    }
    e.value().attrs().next().is_none()
        && e.prev_siblings()
            .find_map(ElementRef::wrap)
            .is_some_and(blank_row)
        && e.next_siblings()
            .find_map(ElementRef::wrap)
            .is_some_and(blank_row)
}

// Some publishers use article-body for the entire page. Prefer a
// dedicated prose region. Only join unlabelled sibling blocks when
// headers and navigation are outside the article.
fn grouped_article_body(e: ElementRef) -> bool {
    if e.value().name() == "section" && body_placement::split_section(e) {
        return true;
    }
    if e.value().name() == "div" {
        if reading::column(e) {
            return true;
        }
        // Editors may put every paragraph and list in a separate wrapper.
        // Score that single body together, stopping at the article boundary.
        if matches!(e.attr("id"), Some("story-body" | "article-body")) {
            let mut paragraphs = 0;
            let mut list = false;
            let single_body = e.child_elements().all(|wrapper| {
                let mut children = wrapper.child_elements();
                if wrapper.value().name() != "div" {
                    return false;
                }
                match children.next().map(|n| n.value().name()) {
                    Some("p") => paragraphs += 1,
                    Some("ol" | "ul") => list = true,
                    _ => return false,
                }
                children.next().is_none()
            });
            if single_body && list && paragraphs >= 2 {
                return true;
            }
        }
        let mut children = e.child_elements();
        if children
            .next()
            .is_some_and(|c| data_attr(c, "data-article-body-stage") == Some("0"))
            && children
                .next()
                .is_some_and(|c| data_attr(c, "data-article-body-stage") == Some("1"))
            && e.ancestors()
                .take(4)
                .filter_map(ElementRef::wrap)
                .any(|c| c.value().name() == "article")
        {
            return true;
        }
    }
    // The editor can split a single report across layout panels. Score
    // these together so a long list or one answer cannot displace the rest.
    if let Some(class) = e.attr("class") {
        if let Some(block) = class.strip_suffix("__content") {
            if report_outline::feature_column(e, block) {
                return true;
            }
        }
        if class == "cmp-container"
            && e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| named(p, "secondary"))
            && e.ancestors()
                .filter_map(ElementRef::wrap)
                .any(|a| a.value().name() == "body" && named(a, "page-article"))
            && e.child_elements().nth(1).is_some()
            && e.child_elements()
                .all(|c| named(c, "section") && named(c, "responsivegrid"))
        {
            return true;
        }
        if class == "entry-content"
            && e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| p.value().name() == "article")
            && e.child_elements()
                .filter(|c| {
                    named(*c, "group")
                        && c.descendants()
                            .filter_map(ElementRef::wrap)
                            .any(|p| named(p, "wp-block-paragraph"))
                })
                .nth(1)
                .is_some()
        {
            return true;
        }
        if class == "longform-blocks" {
            return e.child_elements().nth(1).is_some()
                && e.child_elements().all(|c| named(c, "container-longform"));
        }
        if class.ends_with("ArticleContent__text")
            && e.child_elements()
                .filter(|c| named(*c, "md"))
                .nth(1)
                .is_some()
            && e.ancestors()
                .take(3)
                .filter_map(ElementRef::wrap)
                .any(|p| p.value().name() == "article")
        {
            return true;
        }
    }
    if named(e, "itemBody") && e.child_elements().any(|c| named(c, "itemFullText")) {
        return true;
    }
    // The opening and expandable parts are sibling containers. Scoring
    // them independently can lose short paragraphs in the opening.
    if e.attr("data-testid") == Some("article-body")
        && e.child_elements().any(|c| named(c, "read-more-wrapper"))
    {
        return true;
    }
    if e.attr("class").is_some_and(|s| s.contains("ck-editor"))
        && named(e, "ck-editor")
        && named(e, "article")
    {
        return true;
    }
    if e.value().name() == "div" && named(e, "article_body") && named(e, "highLightSearchTarget") {
        return true;
    }
    if e.attr("class") == Some("arabiana-article-content")
        && e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.value().name() == "article")
    {
        return true;
    }
    if e.value().name() == "div"
        && e.attr("class").is_some_and(|s| s.contains("article-prose"))
        && named(e, "article-prose")
    {
        return e.parent().and_then(ElementRef::wrap).is_some_and(|a| {
            a.value().name() == "article" && a.attr("id") == Some("article-body")
        });
    }
    e.value().name() == "article"
        && e.attr("id") == Some("article-body")
        && e.child_elements()
            .filter(|d| {
                d.value().name() == "div" && d.attr("class").is_none() && d.attr("id").is_none()
            })
            .nth(1)
            .is_some()
        && !e
            .child_elements()
            .any(|d| matches!(d.value().name(), "header" | "h1" | "footer" | "nav"))
}

// A short schedule can lose to a verbose sidebar. Confirm the introductory
// paragraph against the description before grouping it with its list.
fn described_schedule(doc: &Html, e: ElementRef) -> bool {
    if !named(e, "prose") {
        return false;
    }
    let Some(p) = e
        .child_elements()
        .next()
        .filter(|p| p.value().name() == "p")
    else {
        return false;
    };
    let lead = normalize(&p.text().collect::<String>());
    lead.ends_with(':')
        && lead.chars().nth(49).is_some()
        && e.child_elements()
            .any(|c| matches!(c.value().name(), "ul" | "ol"))
        && open_graph(doc.root_element(), "og:description").is_some_and(|d| d.starts_with(&lead))
}

// CSS modules split a story into separately wrapped prose blocks.
// Share a body only within one article, leaving explicit bodies intact.
fn prose_body(
    doc: &Html,
    e: ElementRef,
    parent: &Block,
    segments: &HashSet<&str>,
) -> Option<NodeId> {
    if let Some(key) = report_outline::section_key(doc, e) {
        return Some(key);
    }
    // The fields before and after a read-more control share a single report.
    if e.attr("id") == Some("readmore-root")
        && e.child_elements().map(|n| n.attr("id")).eq([
            Some("story-content"),
            Some("readmore-box"),
            Some("story-hidden"),
        ])
    {
        return Some(e.id());
    }
    // Use a shared body key only for editorial panels. The intervening
    // recommendations, ads and navigation must not inherit that key.
    if let Some(class) = e.attr("class") {
        // Numbered press-release sections can each have their own layout
        // wrapper. Keep the introduction and later sections in one story.
        if class == "l-sec"
            && e.value().name() == "section"
            && e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|main| main.value().name() == "main" && named(main, "re-news"))
            && e.child_elements().any(|inner| {
                inner
                    .child_elements()
                    .any(|h| matches!(h.value().name(), "h1" | "h2"))
            })
        {
            return Some(parent.id);
        }
        // In a prose column, a table of figures can otherwise outscore
        // both the introductory paragraph and the caveats below it.
        if class.starts_with("article-reader_text__")
            && named(e, "prose")
            && e.child_elements().any(|c| {
                c.attr("class")
                    .is_some_and(|s| s.starts_with("article-reader_tableScroll__"))
            })
        {
            return Some(e.id());
        }
        if parent.article == Some(parent.id) {
            if e.value().name() == "section" && matches!(class, "vf-open" | "vf-sec") {
                return parent.article;
            }
            // Only join panels split by recommendations. In ordinary
            // articles the lead can be outside the content panels.
            if class == "single-content" {
                fn split<'a>(
                    mut siblings: impl Iterator<Item = ego_tree::NodeRef<'a, scraper::Node>>,
                ) -> bool {
                    siblings
                        .find_map(ElementRef::wrap)
                        .is_some_and(|c| named(c, "related-posts"))
                        && siblings
                            .find_map(ElementRef::wrap)
                            .is_some_and(|c| named(c, "single-content"))
                }
                if split(e.prev_siblings()) || split(e.next_siblings()) {
                    return parent.article;
                }
            }
        }
        // Repeated CSS-module paragraph panels belong to the enclosing article.
        if class.starts_with("Content_Content__")
            && parent.article.is_some()
            && e.ancestors()
                .nth(2)
                .is_some_and(|a| Some(a.id()) == parent.article)
        {
            // The same series can mix paragraphs, heading-and-text blocks
            // and lists. The closing linked topic directory is separate.
            if e.child_elements().any(|panel| match panel.value().name() {
                "p" => {
                    !(panel.text().next().is_some_and(|s| s.trim() == "Get")
                        && panel
                            .child_elements()
                            .filter(|c| c.attr("href").is_some())
                            .nth(2)
                            .is_some()
                        && panel
                            .child_elements()
                            .next()
                            .is_some_and(|a| a.text().any(|s| s.trim() == "Latest News")))
                }
                "h2" | "h3" => true,
                "div" => panel
                    .child_elements()
                    .next()
                    .is_some_and(|n| matches!(n.value().name(), "h2" | "h3" | "ul" | "ol")),
                _ => false,
            }) {
                return parent.article;
            }
        }
        if (class.starts_with("text_text__") || class.starts_with("image_image-widget__"))
            && e.parent()
                .and_then(ElementRef::wrap)
                .and_then(|p| p.attr("class"))
                .is_some_and(|c| c.starts_with("widgets_article-widgets__"))
        {
            return Some(parent.id);
        }
        if class.starts_with("abt-") && (named(e, "abt-lk") || named(e, "abt-sec-lk")) {
            return e
                .ancestors()
                .take(10)
                .filter_map(ElementRef::wrap)
                .find(|a| a.attr("id") == Some("selectable-content"))
                .map(|a| a.id());
        }
    }
    if named(e, "content-detail")
        && e.parent()
            .and_then(ElementRef::wrap)
            .and_then(|p| p.attr("id")?.strip_prefix("paragraph-"))
            .is_some_and(|n| n.parse::<usize>().is_ok())
    {
        return e
            .ancestors()
            .nth(1)
            .and_then(ElementRef::wrap)
            .filter(|a| named(*a, "detail"))
            .map(|a| a.id());
    }
    if parent.article.is_some()
        && named(e, "prose")
        && (named(e, "before-ad") || named(e, "after-ad"))
    {
        return Some(parent.id);
    }
    // Numbered pages can span multiple rows in a single infinite-scroll item.
    if named(e, "pagedItems") && data_attr(e, "data-index").is_some() {
        return e
            .ancestors()
            .take(5)
            .filter_map(ElementRef::wrap)
            .find(|p| p.attr("data-has-any-content-steps").is_some())
            .map(|p| p.id());
    }
    // Use the excluded promotion as a shared group key for the two
    // prose sections, without admitting unrelated siblings.
    if e.value().name() == "section"
        && e.attr("id")
            .is_some_and(|id| id.ends_with("-promo") && id.contains("-content-"))
    {
        return [
            e.prev_siblings().find_map(ElementRef::wrap),
            next_element(e),
        ]
        .into_iter()
        .flatten()
        .find(|v| v.attr("id") == Some("promo"))
        .map(|v| v.id());
    }
    // Each text column can live under its own grid and ad slot.
    if e.value().name() == "div"
        && e.attr("class")
            .is_some_and(|v| v.contains("article-column__content"))
        && named(e, "article-column__content")
        && parent.article.is_some()
        && e.ancestors()
            .take(3)
            .filter_map(ElementRef::wrap)
            .any(|a| named(a, "article-column"))
    {
        return e
            .ancestors()
            .take(5)
            .filter_map(ElementRef::wrap)
            .find(|a| named(*a, "article__main"))
            .map(|a| a.id());
    }
    if e.value().name() == "section" && named(e, "scroll-section") && named(e, "content-slice") {
        return e
            .parent()
            .and_then(ElementRef::wrap)
            .filter(|a| named(*a, "slice-wrapper"))
            .and_then(|a| a.parent())
            .and_then(ElementRef::wrap)
            .filter(|a| a.value().name() == "main")
            .map(|a| a.id());
    }
    // Drupal free-text paragraphs share a field across related article cards.
    if e.value().name() == "div" && named(e, "paragraph--type--free-text") {
        let item = e.parent().and_then(ElementRef::wrap)?;
        if named(item, "field__item") {
            return item
                .parent()
                .and_then(ElementRef::wrap)
                .filter(|field| named(*field, "field__items"))
                .map(|field| field.id());
        }
    }
    if e.value().name() == "section" && named(e, "news-content") && parent.article.is_some() {
        return Some(e.id());
    }
    if e.value().name() != "div" {
        return None;
    }
    // Group article text blocks around intervening media, excluding
    // social link strips with a single link-heavy paragraph.
    if parent.article.is_some() && data_attr(e, "data-block") == Some("text") {
        if e.descendants()
            .filter_map(ElementRef::wrap)
            .filter(|a| a.value().name() == "a")
            .nth(3)
            .is_some()
            && e.descendants()
                .filter_map(ElementRef::wrap)
                .filter(|a| a.value().name() == "p")
                .nth(1)
                .is_none()
        {
            return None;
        }
        return e
            .parent()
            .and_then(ElementRef::wrap)?
            .child_elements()
            .take(16)
            .find(|a| a.attr("data-block") == Some("text"))
            .map(|a| a.id());
    }
    if data_attr(e, "data-test-id") == Some("text") {
        if let Some(grid) = e
            .ancestors()
            .take(5)
            .filter_map(ElementRef::wrap)
            .find(|a| named(*a, "arr-story-grid") && named(*a, "arr--photo-story-template-wrapper"))
        {
            return Some(grid.id());
        }
        // A single card can share its parent with a login prompt. Only
        // promote the parent when it actually joins separate story cards.
        if named(e, "arr--text-element") {
            let card = e.ancestors().nth(1).and_then(ElementRef::wrap)?;
            if named(card, "arr--story-page-card-wrapper")
                && card
                    .prev_siblings()
                    .chain(card.next_siblings())
                    .filter_map(ElementRef::wrap)
                    .any(|other| named(other, "arr--story-page-card-wrapper"))
            {
                return card.parent().map(|container| container.id());
            }
        }
        return None;
    }
    let classes = e.attr("class")?;
    // Group multi-paragraph columns within one page-builder section.
    if classes.contains("bt_bb_headline_subheadline")
        && named(e, "bt_bb_headline_subheadline")
        && e.child_elements()
            .filter(|c| c.value().name() == "br")
            .nth(1)
            .is_some()
    {
        return e
            .ancestors()
            .take(12)
            .filter_map(ElementRef::wrap)
            .find(|a| a.value().name() == "section")
            .filter(|a| named(*a, "bt_bb_section"))
            .map(|a| a.id());
    }
    // A single story can be split into deep text or photo cards.
    // Score only those blocks together within their nearest shared frame.
    if classes.contains("block_block_mini_article") && named(e, "block_block_mini_article") {
        return e
            .parent()
            .and_then(ElementRef::wrap)
            .filter(|a| named(*a, "landing-page__zone"))
            .map(|a| a.id());
    }
    // Each column contains just one segment of the same article.
    if (classes.contains("wrapper--detail__body")
        && named(e, "wrapper--detail__body")
        && e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| named(p, "wrapper--detail")))
        || (classes.contains("article__content")
            && named(e, "article__content")
            && e.ancestors()
                .nth(1)
                .and_then(ElementRef::wrap)
                .and_then(|p| p.attr("id"))
                .is_some_and(|id| id.starts_with("columns-wrapper-")))
    {
        return parent.article;
    }
    if classes.contains("article__detail__body") && named(e, "article__detail__body") {
        // Text and gallery sections can alternate within one article. The
        // section itself also scores its header and unrelated links. Use
        // the first body as a shared key without including those siblings.
        return Some(
            e.parent()
                .and_then(ElementRef::wrap)
                .filter(|p| p.value().name() == "section" && named(*p, "article__detail"))
                .and_then(|p| {
                    p.child_elements()
                        .take(8)
                        .find(|v| named(*v, "article__detail__body"))
                })
                .map_or(e.id(), |p| p.id()),
        );
    }
    if classes.contains("entry-content")
        && named(e, "entry-content")
        && e.child_elements()
            .any(|c| c.value().name() == "section" && named(c, "pucp-content-block"))
    {
        return Some(e.id());
    }
    // One rich-text export can span several widgets. Ignore sibling
    // recommendations without the editor's paragraph paths.
    if classes.contains("elementor-widget-shortcode")
        && named(e, "elementor-widget-shortcode")
        && e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|v| named(v, "elementor-widget-wrap"))
        && e.descendants()
            .take(48)
            .filter_map(ElementRef::wrap)
            .any(|v| v.value().name() == "p" && v.attr("data-path-to-node").is_some())
    {
        return Some(parent.id);
    }
    // Some WordPress stories combine direct paragraphs and arbitrarily
    // deep text blocks in one post. Keep both under the same content root.
    if classes == "entry-content"
        && e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| named(p, "type-post"))
        && e.child_elements().any(|v| {
            v.attr("data-type") == Some("text") && named(v, "article__block")
                || v.value().name() == "h1"
                    && named(v, "art-title")
                    && e.child_elements().take(24).any(|c| named(c, "art-con"))
        })
    {
        return Some(e.id());
    }
    // Story sections may repeat paragraph IDs across ad breaks. Only join
    // the marked content, never siblings like related links or promotions.
    if classes.contains("content-detail")
        && named(e, "content-detail")
        && data_attr(e, "data-news-content").is_some_and(|v| !v.is_empty())
        && e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.attr("id") == Some("paragraph"))
    {
        return Some(parent.id);
    }
    // Page builders can wrap each rich-text block and photograph separately.
    // Share the group key only among its editorial paragraph blocks.
    if classes.contains("elem_paragraph") && named(e, "elem_paragraph") && named(e, "wzg") {
        return e
            .parent()
            .and_then(ElementRef::wrap)
            .filter(|w| named(*w, "pbNestedWrapper"))
            .and_then(|w| w.parent())
            .and_then(ElementRef::wrap)
            .filter(|g| named(*g, "pbNested"))
            // The group itself also scores unmarked siblings. Anchor on
            // its first rich-text block to keep those scores separate.
            .and_then(|g| {
                g.child_elements()
                    .take(8)
                    .filter(|w| named(*w, "pbNestedWrapper"))
                    .filter_map(|w| w.child_elements().next())
                    .find(|b| named(*b, "elem_paragraph") && named(*b, "wzg"))
            })
            .map(|b| b.id());
    }
    // The section interleaves prose with unrelated article cards.
    if classes.contains("i-atom-text") && named(e, "i-atom-text") {
        return e
            .parent()
            .and_then(ElementRef::wrap)
            .filter(|s| s.value().name() == "section" && named(*s, "r-i-articles-content__atoms"))
            .map(|s| s.id());
    }
    if !segments.is_empty()
        && parent.article.is_none()
        && classes.contains("payload-richtext")
        && !named(e, "cms-html")
        && named(e, "payload-richtext")
    {
        // A subsegment can contain the prose or the entire section.
        // Use the outer completed container shared by sibling sections.
        return e
            .ancestors()
            .filter_map(ElementRef::wrap)
            .skip_while(|v| v.value().name() != "section")
            .filter(|v| v.attr("id").is_some_and(|s| segments.contains(s)))
            .last()
            .map(|v| v.id());
    }
    // Group only editorial columns. Neighbouring widgets share the same
    // outer layout, so assigning the whole wrapper to the story adds noise.
    if classes == "cnt" {
        let main = e.parent().and_then(ElementRef::wrap)?;
        if !named(main, "articleContainer__main") {
            return None;
        }
        // Use the first column as the scoring key. Using the parent
        // collides with widgets that also contribute to its score.
        return main
            .child_elements()
            .take(6)
            .find(|v| v.attr("class") == Some("cnt"))
            .map(|v| v.id());
    }
    if parent.article.is_none()
        && (classes.contains("wpb_text_column") || classes.contains("vc_cta3-content"))
        && (named(e, "wpb_text_column") || named(e, "vc_cta3-content"))
    {
        let wrapper = e
            .ancestors()
            .take(12)
            .filter_map(ElementRef::wrap)
            .find(|p| p.value().name() == "section" && named(*p, "wpb-content-wrapper"))?;
        return wrapper
            .ancestors()
            .take(5)
            .filter_map(ElementRef::wrap)
            .any(|p| named(p, "singleContent"))
            .then_some(wrapper.id());
    }
    let id = parent.article?;
    if classes.contains("lite-youtube-disabled")
        && named(e, "lite-youtube-disabled")
        && e.child_elements().any(|p| p.value().name() == "p")
    {
        return Some(id);
    }
    if classes.contains("RichText")
        && named(e, "RichText")
        && e.child_elements().any(|c| c.value().name() == "p")
    {
        return e
            .ancestors()
            .take(8)
            .filter_map(ElementRef::wrap)
            .take_while(|v| v.id() != id)
            .find(|v| v.value().name() == "section")
            .map(|section| section.id());
    }
    if classes.contains("wpb_text_column") && named(e, "wpb_text_column") {
        // Page builders also use text columns for author bios and contacts.
        // Only group columns within an entry or direct editorial sections.
        for container in e
            .ancestors()
            .filter_map(ElementRef::wrap)
            .take_while(|v| v.id() != id)
        {
            if named(container, "entry-content")
                && container
                    .parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|p| named(p, "post-content"))
            {
                return Some(container.id());
            }
            if container.value().name() == "section"
                && container.parent().is_some_and(|v| v.id() == id)
            {
                return Some(id);
            }
        }
        return None;
    }
    if classes.contains("tw-typography-prose") && named(e, "tw-typography-prose") {
        return Some(id);
    }
    if !classes.contains("styles_prose__")
        || !e.value().classes().any(|c| c.starts_with("styles_prose__"))
    {
        return None;
    }
    let article = ElementRef::wrap(doc.tree.get(id)?)?;
    (article.value().name() == "article"
        && article
            .value()
            .classes()
            .any(|c| c.starts_with("styles_content__")))
    .then_some(id)
}

// A video story can have no transcript. Require the labeled lead and a
// text-free video body to be the entire contents of the same main column.
fn video_only_lead(lead: ElementRef) -> bool {
    if lead.attr("data-field") != Some("sapo")
        || !lead
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.value().name() == "main" && p.child_elements().next() == Some(lead))
    {
        return false;
    }
    next_element(lead).is_some_and(|body| {
        body.attr("data-field") == Some("body")
            && next_element(body).is_none()
            && body.text().all(|t| t.trim().is_empty())
            && body.descendants().filter_map(ElementRef::wrap).any(|v| {
                v.value().name() == "video" && v.attr("src").is_some_and(|s| !s.is_empty())
            })
    })
}

fn parse_document(
    doc: &Html,
    url: &str,
    language: &str,
    segments: &HashSet<&str>,
    retry: bool,
) -> Article {
    parse_page(doc, url, language, segments, retry, None, &|| false)
}

fn parse_page(
    doc: &Html,
    url: &str,
    language: &str,
    segments: &HashSet<&str>,
    retry: bool,
    excluded_blocks: Option<&HashSet<NodeId>>,
    allow_runs: &dyn Fn() -> bool,
) -> Article {
    let root = doc.root_element();
    // A hidden subscription widget does not withhold its public neighbours.
    // Reconsider a label only during the main walk, where each child still
    // has to pass visibility checks and a declared page lock takes priority.
    let layout = layout_recovery::Page::new(doc, url);
    let meta_lang = metadata_language(root);
    let lang = if language.is_empty() {
        meta_lang.as_deref().unwrap_or("en")
    } else {
        language
    };
    let language = lang
        .split(['-', '_'])
        .next()
        .unwrap_or("en")
        .to_ascii_lowercase();
    let words = stopwords(&language);
    let mut dates = [None; DATES.len()];
    let (mut title, mut h1) = (String::new(), String::new());
    let mut description = None;
    let mut banner_title = None;
    let (mut og_property, mut og_name): (Option<&str>, Option<&str>) = (None, None);
    let mut blocks: Vec<Block> = Vec::new();
    let mut cell = None;
    let mut chart = None;
    let mut galleries = HashMap::new();
    let mut update_count = 0;
    let mut numbered_pages = HashMap::new();
    let mut split_articles = HashMap::new();
    let mut passages = Vec::new();
    let mut video_leads = Vec::new();
    let mut schedules = Vec::new();
    let mut next_row = None;
    let mut paper_abstracts = Vec::new();
    let mut skip = None;
    let mut error_wrapper = false;
    let mut article_page = false;
    let mut matched_heading = None;
    let mut duplicate_heading = false;
    let mut questions = Vec::new();
    let mut headings = Vec::new();
    let mut summaries = Vec::new();
    let mut restricted = None;
    let mut slides = Vec::new();
    let mut invitation_end = None;
    let mut selected_column = None;
    let mut editor_wall = None;
    let mut access_denied = None;
    // Maintain list and quote boundaries in traversal order. Walking every
    // ancestor of every new block is quadratic on deeply nested documents.
    let mut groups = Vec::new();
    let mut links = Vec::new();
    for edge in root.traverse() {
        match edge {
            Edge::Open(n) => {
                // Dates can occur in a byline that is excluded from body text.
                if let Some(e) = ElementRef::wrap(n) {
                    let tag = e.value().name();
                    if tag == "div" && e.attr("class").is_some_and(|s| s.contains("paywall")) {
                        if e.attr("class") == Some("paywall") {
                            restricted = restricted_panel(e).or(restricted);
                        }
                        // A hidden continuation can leave an unrelated photo caption
                        // scoring above the only visible opening paragraph.
                        if restricted.is_none() && named(e, "paywall") && hidden_control(e) {
                            if let Some(panel) = e.parent().and_then(ElementRef::wrap) {
                                if e.prev_siblings().filter_map(ElementRef::wrap).any(|p| {
                                    p.value().name() == "p"
                                        && p.value()
                                            .classes()
                                            .any(|c| c.ends_with("__first-paragraph"))
                                        && !hidden_control(p)
                                }) && !std::iter::once(panel)
                                    .chain(panel.ancestors().filter_map(ElementRef::wrap))
                                    .any(hidden_control)
                                {
                                    restricted = Some(panel.id());
                                }
                            }
                        }
                    }
                    // Checking every element via attr("pubdate") interns a dynamic
                    // lookup key even when there are no attributes. Inspect both
                    // possible markers in one pass instead.
                    if tag == "meta"
                        || e.value().attrs.iter().any(|(name, _)| {
                            name.ns.is_empty()
                                && matches!(name.local.as_ref(), "itemprop" | "pubdate")
                        })
                    {
                        for (i, (key, val, content)) in DATES.iter().enumerate() {
                            if dates[i].is_none()
                                && e.attr(key).is_some_and(|s| {
                                    s.as_bytes()
                                        .windows(val.len())
                                        .any(|part| part.eq_ignore_ascii_case(val.as_bytes()))
                                })
                            {
                                // The fork checks only the first matching tag, even if its value is missing.
                                dates[i] = Some(e.attr(content));
                            }
                        }
                    }
                }
                if skip.is_some() {
                    continue;
                }
                if let Some(e) = ElementRef::wrap(n) {
                    let tag = e.value().name();
                    // A caption may already enter the body during normal traversal,
                    // before the short-caption recovery pass can check its image.
                    if (tag == "figcaption" || (tag == "div" && named(e, "ImageCaption")))
                        && excluded_caption(e)
                    {
                        skip = Some(n.id());
                        continue;
                    }
                    if tag == "time" && e.attr("datetime").is_some() {
                        update_count += 1;
                    }
                    error_wrapper |= named(e, "error-wrapper");
                    if tag == "div"
                        && headings.len() == 1
                        && summaries.len() < 2
                        && e.attr("class")
                            .is_some_and(|c| c.starts_with("excerpt") || c.starts_with("shortdes"))
                        && (named(e, "excerpt") || named(e, "shortdes"))
                    {
                        summaries.push(e);
                    }
                    if tag == "aside"
                        && headings.len() == 1
                        && summaries.len() < 2
                        && e.next_sibling().is_some_and(|n| {
                            n.value()
                                .as_text()
                                .is_some_and(|s| s.trim().chars().nth(40).is_some())
                        })
                    {
                        summaries.push(e);
                    }
                    if heading_tag(tag) && video_only_lead(e) {
                        video_leads.push(n.id());
                    }
                    let in_story = blocks.last().is_some_and(|b| b.semantic && !b.suppressed);
                    if tag == "h2" {
                        if let Some(end) = subscription_copies(e) {
                            skip = Some(end);
                            continue;
                        }
                    }
                    if in_story && (tag == "p" || heading_tag(tag)) {
                        if let Some(end) = continuation_footer(e) {
                            skip = Some(end);
                            continue;
                        }
                    }
                    if tag == "p" {
                        invitation_end = invitation_end.or_else(|| channel_invitation(e));
                        if let Some(end) = invitation_end {
                            if end == e.id() {
                                invitation_end = None;
                            }
                            skip = Some(n.id());
                            continue;
                        }
                    }
                    if (tag == "div" && publication_conflict(e, &mut access_denied))
                        || (tag == "article" && layout_recovery::competing_article(e, url))
                        || tag == "svg"
                        || hidden_except_svg(e, in_story, segments, retry, false, Some(&layout))
                        || (tag == "p" && (named(e, "copyright-pc") || named(e, "ai_tags_tips")))
                        || (retry
                            && (matches!(tag, "aside" | "footer")
                                || (tag == "form" && !inert_page_form(e) && !reading::form(e))
                                || reading::withheld(e)
                                || id_or_class(e)
                                    .flat_map(str::split_ascii_whitespace)
                                    .any(|v| {
                                        !matches!(v, "has-sidebar-content" | "has-sidebar")
                                            && WIDGET.is_match(v)
                                            && !ad_layout(e, v)
                                            && !widget_setting(e, v)
                                    })))
                        || (tag == "div"
                            && in_story
                            && data_attr(e, "data-faq-block") == Some("true")
                            && blocks.last().and_then(|b| b.article).is_some_and(|id| {
                                passages
                                    .iter()
                                    .any(|p: &Passage| p.article == Some(id) && p.score > 0)
                            }))
                        || (tag == "ul" && named(e, "article-figure-toolbar"))
                    {
                        // A banner can wrap the story header. Confirm its heading
                        // against OG without including banner prose in the body.
                        if e.attr("role") == Some("banner") {
                            if let Some(og) =
                                og_property.filter(|s| s.split_whitespace().count() > 2)
                            {
                                if e.descendants().filter_map(ElementRef::wrap).any(|h| {
                                    h.value().name() == "h1"
                                        && !hidden(h, false, segments, retry, false)
                                        && visible_heading(h, segments) == og
                                }) {
                                    banner_title = Some(og);
                                }
                            }
                        }
                        skip = Some(n.id());
                        continue;
                    }
                    if tag == "div" && editor_wall.is_none() && editor_region(e).is_some() {
                        editor_wall = Some(n.id());
                    }
                    if tag == "section"
                        && named(e, "abstract")
                        && e.next_siblings()
                            .filter_map(ElementRef::wrap)
                            .any(|s| s.value().name() == "section" && named(s, "references"))
                        && e.parent().and_then(ElementRef::wrap).is_some_and(|parent| {
                            parent.child_elements().all(|s| {
                                matches!(s.value().name(), "style" | "script")
                                    || s.value().name() == "section"
                                        && (["authors", "keywords", "abstract", "references"]
                                            .iter()
                                            .any(|name| named(s, name))
                                            || (named(s, "downloads_chart")
                                                && !s
                                                    .descendants()
                                                    .filter_map(ElementRef::wrap)
                                                    .any(|e| e.value().name() == "p"))
                                            || story_focus::title_only(s)
                                            || s.child_elements().any(|list| {
                                                list.value().name() == "ul"
                                                    && list.child_elements().all(|li| {
                                                        li.child_elements()
                                                            .any(|a| a.attr("href").is_some())
                                                    })
                                            }) && s
                                                .child_elements()
                                                .all(|c| matches!(c.value().name(), "h2" | "ul")))
                            })
                        })
                    {
                        paper_abstracts.push(e.id());
                    }
                    if matches!(tag, "ol" | "ul" | "blockquote") || inline::slide_item(e.value()) {
                        groups.push((n.id(), (tag != "ul").then_some(n.id())));
                    }
                    // A slide heading labels its first paragraph. A heading
                    // alone (often a video promotion) is not a passage.
                    if tag == "h2" && named(e, "paragraph-headline") {
                        questions.push(e);
                    }
                    if matches!(tag, "h2" | "h3") {
                        if let Some(slide) = blocks.last_mut().filter(|b| b.slide) {
                            slide.heading = Some(normalize(&e.text().collect::<String>()));
                            skip = Some(n.id());
                            continue;
                        }
                    }
                    let gallery = if tag == "figcaption" {
                        gallery_body(e, &mut galleries)
                    } else {
                        None
                    };
                    if tag == "h2"
                        && e.parent()
                            .and_then(ElementRef::wrap)
                            .and_then(|p| p.attr("class"))
                            .is_some_and(|c| c.contains("Gallery") || c.contains("gallery"))
                    {
                        slides.push(e);
                    }
                    match tag {
                        // Some charts consist entirely of labelled text rows.
                        // Use the regular traversal so hidden rows stay excluded.
                        "figure"
                            if chart.is_none()
                                && chart_heading(e)
                                && e.child_elements().any(|v| v.value().name() == "div")
                                && !e.child_elements().any(|v| {
                                    matches!(v.value().name(), "img" | "picture" | "video")
                                }) =>
                        {
                            chart = Some(n.id())
                        }
                        // Layout tables often wrap the whole page, including recommendations.
                        "td" | "th"
                            if cell.is_none()
                                && e.ancestors()
                                    .take(3)
                                    .filter_map(ElementRef::wrap)
                                    .find(|a| a.value().name() == "table")
                                    .is_some_and(|t| {
                                        t.attr("role") != Some("presentation")
                                            && (t.attr("width").is_none()
                                                && (t.attr("cellpadding").is_none()
                                                    || t.attr("data-sheets-root").is_some())
                                                || t.parent()
                                                    .and_then(ElementRef::wrap)
                                                    .is_some_and(|s| {
                                                        s.attr("data-mw-section-id").is_some()
                                                    }))
                                    }) =>
                        {
                            cell = Some(n.id())
                        }
                        // Plain captions can be the entire story on gallery pages.
                        // Leave them in their original block unless they were filtered.
                        "figcaption"
                            if gallery.is_none()
                                && chart.is_none()
                                && !compact_photo(e)
                                && !std::iter::once(e)
                                    .chain(e.parent().and_then(ElementRef::wrap))
                                    .chain(e.child_elements())
                                    .any(|v| id_or_class(v).any(|c| CAPTION.is_match(c))) =>
                        {
                            continue
                        }
                        "span" | "b" | "strong"
                            if chart.is_some()
                                && e.prev_siblings()
                                    .find_map(ElementRef::wrap)
                                    .is_some_and(|s| s.value().name() == "span") =>
                        {
                            if let Some(b) = blocks.last_mut() {
                                b.text.push_text(" ", n, b.id);
                            }
                        }
                        "title" => {
                            if title.is_empty() {
                                title = normalize(&e.text().collect::<String>());
                            }
                            // Streamed metadata can arrive inside the body.
                            skip = Some(n.id());
                        }
                        "h1" => {
                            let s = visible_heading(e, segments);
                            if !s.is_empty() {
                                headings.push(e);
                            }
                            if s.chars().nth(11).is_some() && og_property == Some(s.as_str()) {
                                duplicate_heading |= matched_heading.replace(e).is_some();
                            }
                            if s.split_whitespace().count() > 2
                                && s.chars().count() > h1.chars().count()
                            {
                                h1 = s
                            }
                            skip = Some(n.id());
                        }
                        "meta" => {
                            // The fork trims OG content but collapses whitespace only in headings.
                            let content = e.attr("content").unwrap_or("").trim();
                            article_page |=
                                e.attr("property") == Some("og:type") && content == "article";
                            if e.attr("property") == Some("og:description") {
                                description.get_or_insert(content);
                            }
                            if e.attr("property") == Some("og:title") {
                                og_property.get_or_insert(content);
                            }
                            if e.attr("name") == Some("og:title") {
                                og_name.get_or_insert(content);
                            }
                        }
                        "sup" if chart.is_some() => {
                            if report_figures::table_citation(
                                e,
                                blocks.last(),
                                passages.last(),
                                &layout,
                            )
                            .is_some()
                            {
                                skip = Some(n.id());
                            }
                        }
                        "a" => {
                            if let Some(b) = blocks
                                .last_mut()
                                .filter(|b| b.paragraph_tag && b.linked == 0)
                            {
                                let prefix = b.text.raw().trim_end();
                                // A linked, italicized title opening a quotation identifies its source.
                                b.linked_heading |= prefix.is_empty()
                                    && e.child_elements()
                                        .next()
                                        .is_some_and(|c| c.value().name() == "em")
                                    && e.parent().and_then(ElementRef::wrap).is_some_and(|p| {
                                        p.id() == b.id
                                            && p.prev_siblings()
                                                .find_map(ElementRef::wrap)
                                                .is_none()
                                            && p.parent().and_then(ElementRef::wrap).is_some_and(
                                                |q| {
                                                    q.value().name() == "blockquote"
                                                        && q.attr("class").is_none()
                                                },
                                            )
                                            && next_element(p).is_some()
                                    });
                                b.labeled_map = b.article.is_some()
                                    && prefix.ends_with([':', '：'])
                                    && e.attr("href")
                                        .is_some_and(|url| url.contains("/maps/search/"));
                                b.introduces_quote = prefix.split_whitespace().nth(2).is_some()
                                    && e.parent()
                                        .and_then(ElementRef::wrap)
                                        .filter(|p| p.id() == b.id)
                                        .and_then(next_element)
                                        .is_some_and(|next| next.value().name() == "blockquote");
                                b.sentence_before_link = prefix.ends_with(['.', '!', '?'])
                                    && prefix.split_whitespace().count() >= 2;
                            }
                            // HTML5 adoption can move children of a misnested anchor.
                            // ego-tree 0.10 may then close its last child without
                            // emitting a close edge for the anchor itself.
                            let end = n
                                .last_child()
                                .filter(|child| child.parent() != Some(n))
                                .unwrap_or(n);
                            let emphasized_link = n
                                .parent()
                                .and_then(ElementRef::wrap)
                                .is_some_and(|e| matches!(e.value().name(), "strong" | "b"));
                            links.push((end.id(), emphasized_link));
                        }
                        "br" => {
                            // A body written directly into a div may use line breaks
                            // instead of paragraph tags. Score its paragraphs separately.
                            if let Some((b, parents)) = blocks.split_last_mut() {
                                // Keep a span-based story together when scoring so its
                                // preceding subtitle stays in the selected article.
                                let redundant_break = b.semantic
                                    && !b.paragraph
                                    && e.parent().and_then(ElementRef::wrap).is_some_and(|s| {
                                        s.value().name() == "span"
                                            && s.parent().and_then(ElementRef::wrap).is_some_and(
                                                |p| p.id() == b.id && named(p, "newsView"),
                                            )
                                            && redundant_span_break(e, s)
                                    });
                                if b.body == Some(b.id)
                                    && !b.paragraph
                                    && b.text.raw().len() >= 180
                                    && e.parent()
                                        .and_then(ElementRef::wrap)
                                        .is_some_and(|p| article_body(p) && named(p, "article_con"))
                                {
                                    finish(b, parents, words, &mut passages);
                                } else if !redundant_break {
                                    b.text.push_break()
                                }
                            }
                        }
                        "div" if blocks.last().is_some_and(|b| b.fragmented) => {}
                        "body" | "main" | "article" | "section" | "div" | "p" | "blockquote"
                        | "aside" | "footer" | "form" | "li" | "h2" | "h3" | "h4" | "h5" | "h6"
                        | "pre" | "figcaption" | "strong" | "small" | "span" | "table"
                        | "summary"
                            if (!matches!(tag, "strong" | "small")
                                && (tag != "table" || named(e, "vevent"))
                                // A summary outside details can be a publisher's prose block.
                                && (tag != "summary" || (named(e,"post-paragraph")
                                    && !e.ancestors().filter_map(ElementRef::wrap).any(|v|v.value().name()=="details")))
                                && (tag != "span"
                                    || named(e, "figure-caption") && image_caption(e)))
                                || chart
                                    .is_some_and(|id| e.parent().is_some_and(|p| p.id() == id)) =>
                        {
                            if let Some((last, parents)) = blocks.split_last_mut() {
                                finish(last, parents, words, &mut passages)
                            }
                            // Legacy sharing forms and WordPress comment templates may enclose a story.
                            // Only re-enter the explicit article column.
                            let column = tag == "div"
                                && blocks.last().is_some_and(|b| b.suppressed)
                                && (embedded_post(e)
                                    || e.attr("id") == Some("articleText")
                                        && e.parent()
                                            .and_then(ElementRef::wrap)
                                            .is_some_and(|p| p.value().name() == "form"))
                                && e.descendants()
                                    .filter_map(ElementRef::wrap)
                                    .filter(|p| {
                                        p.value().name() == "p"
                                            && p.text().flat_map(str::chars).nth(59).is_some()
                                    })
                                    .nth(1)
                                    .is_some();
                            if tag == "form" {
                                selected_column = reading::form_column(e, url);
                            }
                            let recovered = column
                                || selected_column == Some(e.id())
                                || (tag == "div"
                                    && in_story
                                    && named(e, "elementor-widget-theme-post-content"))
                                || (!segments.is_empty() && streamed_body(e, segments))
                                || retry
                                    && (layout_body(e)
                                        || reading::region(e)
                                            && blocks.last().is_some_and(|b| b.suppressed));
                            let region = recovered
                                || story_region(e, in_story)
                                || tag == "footer"
                                    && in_story
                                    && named(e, "txt-note")
                                    && e.child_elements().any(|a| {
                                        a.attr("href").is_some_and(|s| s.starts_with("mailto:"))
                                    });
                            // A pull quote can support surrounding prose without scoring as a story.
                            let pullquote = tag == "aside"
                                && (in_story
                                    && (named(e, "pullquote")
                                        || named(e, "keret")
                                            && e.child_elements()
                                                .any(|c| named(c, "keret__title")))
                                    || named(e, "rcwtv-summary-box")
                                        && e.parent()
                                            .and_then(ElementRef::wrap)
                                            .is_some_and(|parent| named(parent, "post_content")));
                            let suppressed = !region
                                && !pullquote
                                && (matches!(tag, "aside" | "footer")
                                    || (tag == "div"
                                        && e.attr("class")
                                            .is_some_and(|s| s.contains("wp-block-comments"))
                                        && named(e, "wp-block-comments"))
                                    || (tag == "form"
                                        && !(retry && inert_page_form(e))
                                        && (selected_column.is_some() || !web_forms_page(e)))
                                    || blocks.last().is_some_and(|b| b.suppressed));
                            let schedule = tag == "div" && described_schedule(doc, e);
                            if schedule {
                                schedules.push(n.id());
                            }
                            let semantic = region
                                || schedule
                                || blocks.last().is_some_and(|b| b.semantic)
                                || tag == "div"
                                    && e.attr("class").is_some_and(|c| {
                                        c.contains("caption") && CAPTION.is_match(c)
                                    })
                                    && caption_column(e);
                            let image_credit = photo_credit(e);
                            // A single story can split its paragraphs across nested
                            // article tags. Only inherit within this marked text block.
                            let continuation = matches!(tag, "article" | "div")
                                && named(e, "articlecontent")
                                && e.parent()
                                    .and_then(ElementRef::wrap)
                                    .is_some_and(|p| named(p, "ArticleBody"))
                                && blocks.last().is_some_and(|p| p.article.is_some());
                            let chart_row = tag == "figcaption"
                                && gallery.is_none()
                                && compact_photo(e)
                                || tag == "div"
                                    && blocks.last().is_some_and(|b| b.chart_row)
                                    && e.parent().and_then(ElementRef::wrap).is_some_and(|p| {
                                        p.value().name() == "figcaption" && compact_photo(p)
                                    })
                                || e.attr("role") == Some("row")
                                    && e.descendants().filter_map(ElementRef::wrap).any(|c| {
                                        c.value().name() == "time" && c.attr("datetime").is_some()
                                    })
                                    && e.parent()
                                        .and_then(ElementRef::wrap)
                                        .is_some_and(|a| a.attr("role") == Some("rowgroup"))
                                || chart.is_some()
                                    && (matches!(tag, "div" | "figcaption" | "strong" | "small")
                                        || tag == "p"
                                            // A linked footnote number alone is not chart data.
                                            && (e.children().filter_map(|n| n.value().as_text())
                                                .any(|t| t.bytes().any(|b| b.is_ascii_digit()))
                                                || e.child_elements().any(|v|v.value().name()=="span" && v.child_elements().next().is_none() && v.text().any(|t|t.bytes().any(|b| b.is_ascii_digit())))));
                            let caption = chart_row
                                || tag == "figcaption" && gallery.is_none()
                                || image_caption(e)
                                || blocks.last().is_some_and(|p| p.caption);
                            // Some stories paginate prose across separate columns. A feed
                            // can contain several stories with independent page numbers.
                            let page = e
                                .attr("data-page-url")
                                .filter(|url| {
                                    url.len() > 1
                                        && tag == "div"
                                        && named(e, "page")
                                        && e.attr("data-page")
                                            .is_some_and(|v| v.parse::<usize>().is_ok())
                                })
                                .map(|url| *numbered_pages.entry(url).or_insert(n.id()));
                            // The same article can resume in a second column after an ad.
                            // An editor may use one nested article per section.
                            // Match the enclosing series, never all articles on a page.
                            let section = (tag == "article" && named(e, "BlocksArticleFirstItem"))
                                .then(|| {
                                    let group = e.ancestors().nth(1).and_then(ElementRef::wrap)?;
                                    (named(group, "BlocksArticleBody-items")
                                        && group
                                            .parent()
                                            .and_then(ElementRef::wrap)
                                            .is_some_and(|p| named(p, "ArticlePage-articleBody"))
                                        && e.child_elements()
                                            .any(|p| named(p, "BlocksArticleFirstItem-body")))
                                    .then_some(group.id())
                                })
                                .flatten();
                            let split = (tag == "article" && named(e, "tmd-articleDetailContent"))
                                .then(|| e.attr("id"))
                                .flatten()
                                .filter(|id| {
                                    !id.is_empty()
                                        && e.child_elements().any(|c| named(c, "cntTp-pages"))
                                })
                                .map(|id| *split_articles.entry(id).or_insert(n.id()))
                                .or(section);
                            let plain_opening =
                                tag == "div" && in_story && layout.plain_opening(e).is_some();
                            let fragmented = tag == "div"
                                && e.attr("class") == Some("paragraph")
                                && !h1.is_empty()
                                && title.split(" | ").next() == Some(&h1)
                                && report_outline::fragmented_paragraph(e, &headings, url)
                                && allow_runs();
                            blocks.push(Block {
                                fragmented,
                                chart_row,
                                caption,
                                id: n.id(),
                                text: InlineText::default(),
                                linked: 0,
                                unlinked_bytes: 0,
                                list_continues: false,
                                heading_tag: heading_tag(tag),
                                paragraph_tag: plain_opening
                                    || fragmented
                                    || matches!(tag, "p" | "summary"),
                                list_item: tag == "li",
                                linked_heading: heading_tag(tag)
                                    && e.parent()
                                        .and_then(ElementRef::wrap)
                                        .is_some_and(review_card),
                                sentence_before_link: false,
                                labeled_map: false,
                                introduces_quote: false,
                                prose_group: groups.last().and_then(|(_, group)| *group),
                                semantic,
                                body: if gallery.is_some() || page.is_some() || split.is_some() {
                                    gallery.or(page).or(split)
                                } else if continuation {
                                    blocks.last().map(|p| p.id)
                                } else if schedule
                                    || recovered
                                    || grouped_article_body(e)
                                    || e.attr("id") == Some("TRT-ARTICLE-BODY-ID")
                                    || article_body(e)
                                    || (retry
                                        && tag == "section"
                                        && named(e, "article-body")
                                        && e.parent()
                                            .and_then(ElementRef::wrap)
                                            .is_some_and(|parent| parent.value().name() == "main"))
                                {
                                    Some(n.id())
                                } else if tag == "article" {
                                    None
                                } else {
                                    blocks.last().and_then(|parent| {
                                        parent.body.or_else(|| prose_body(doc, e, parent, segments))
                                    })
                                },
                                // Keep retry evidence within one page form.
                                article: if gallery.is_some() || split.is_some() {
                                    gallery.or(split)
                                } else if tag == "article" && !continuation
                                    || (retry && tag == "form")
                                {
                                    Some(n.id())
                                } else {
                                    blocks.last().and_then(|parent| parent.article)
                                },
                                suppressed,
                                status: is_status(e),
                                pullquote: pullquote || blocks.last().is_some_and(|b| b.pullquote),
                                slide: inline::slide_item(e.value()),
                                heading: None,
                                image_credit,
                                table_text: false,
                                supplement: caption
                                    || (tag == "div"
                                        && (table_note(e)
                                            || percentage_label(e)
                                            || review_label(e)
                                            || comparison_detail(e)))
                                    || (tag == "div"
                                        && (semantic && (short_layout_cell(e) || article_row(e))
                                            || spaced_item(
                                                e,
                                                passages.last(),
                                                &mut next_row,
                                                &layout,
                                            )))
                                    || deck(e)
                                    || image_credit
                                    || named(e, "captionText")
                                    || (tag == "p"
                                        && e.attr("class")
                                            .is_some_and(|v| v.contains("-Paragraph"))
                                        && e.child_elements().any(|a| {
                                            a.value().name() == "a"
                                                && a.attr("class")
                                                    .is_some_and(|v| v.contains("-InlineLink"))
                                        }))
                                    || (tag == "div"
                                        && named(e, "paragraph")
                                        && e.parent()
                                            .and_then(ElementRef::wrap)
                                            .is_some_and(|p| named(p, "c-cuerpo"))),
                                paragraph: plain_opening
                                    || fragmented
                                    || pullquote
                                    || (tag == "div"
                                        && e.attr("class") == Some("pictext")
                                        && e.prev_siblings()
                                            .find_map(ElementRef::wrap)
                                            .is_some_and(|v| {
                                                v.child_elements()
                                                    .any(|c| c.value().name() == "img")
                                            }))
                                    || (tag == "div"
                                        && e.attr("itemtype")
                                            == Some("https://schema.org/Question"))
                                    || matches!(
                                        tag,
                                        "p" | "li"
                                            | "h2"
                                            | "h3"
                                            | "h4"
                                            | "h5"
                                            | "h6"
                                            | "pre"
                                            | "summary"
                                    ),
                            });
                        }
                        _ => {}
                    }
                } else if let (Some(t), Some(b)) = (n.value().as_text(), blocks.last_mut()) {
                    // The declaration corroborates only the editor blocks.
                    // Unrelated text in the same panel must not win scoring.
                    if b.suppressed
                        || editor_wall.is_some_and(|wall| {
                            !n.ancestors()
                                .take(32)
                                .take_while(|p| p.id() != wall)
                                .filter_map(ElementRef::wrap)
                                .any(|e| e.attr("data-block-type") == Some("unstyled"))
                        })
                    {
                        continue;
                    }
                    // Keep short cells between scored story passages, even with
                    // nested formatting. Reset on flush so later labels stay out.
                    b.table_text |= cell.is_some() && !t.trim().is_empty();
                    if b.fragmented {
                        b.text.push_run(t);
                    } else {
                        b.text.push_text(t, n, b.id);
                    }
                    if let Some(&(_, emphasized_link)) = links.last() {
                        b.linked_heading |= b.paragraph
                            && !t.trim().is_empty()
                            && (emphasized_link
                                || n.parent()
                                    .and_then(ElementRef::wrap)
                                    .is_some_and(|e| matches!(e.value().name(), "strong" | "b")));
                        b.linked += if b.list_item { t.trim().len() } else { t.len() }
                    } else {
                        let part = t.trim();
                        b.list_continues |= b.list_item && b.linked != 0 && !part.is_empty();
                        b.unlinked_bytes += part.len()
                    }
                }
            }
            Edge::Close(n) => {
                if editor_wall == Some(n.id()) {
                    editor_wall = None;
                }
                while links.pop_if(|(end, _)| *end == n.id()).is_some() {}
                if skip.is_some() {
                    if skip == Some(n.id()) {
                        skip = None
                    }
                    continue;
                }
                if chart == Some(n.id()) {
                    chart = None;
                }
                if cell == Some(n.id()) {
                    cell = None;
                }
                groups.pop_if(|(id, _)| *id == n.id());
                if let Some(mut b) = blocks.pop_if(|b| b.id == n.id()) {
                    if b.paragraph && !b.text.raw().trim().is_empty() {
                        if let Some(h) = blocks.last_mut().and_then(|parent| parent.heading.take())
                        {
                            b.text.prepend_heading(&h);
                        }
                    }
                    finish(&mut b, &blocks, words, &mut passages);
                }
            }
        }
    }
    let dates: Vec<_> = dates
        .into_iter()
        .flatten()
        .flatten()
        .map(str::to_owned)
        .collect();
    if let Some(excluded) = excluded_blocks {
        passages.retain(|p| !excluded.contains(&p.id));
    }
    if let Some(panel) = restricted {
        passages.retain(|p| {
            doc.tree
                .get(p.id)
                .is_some_and(|n| n.ancestors().any(|a| a.id() == panel) || p.id == panel)
        });
    }
    if let Some(panel) = repeated_story(&headings, &title, og_property, segments)
        .or_else(|| repeated_story(&slides, &title, og_property, segments))
    {
        let inside = |p: &Passage| {
            doc.tree
                .get(p.id)
                .is_some_and(|node| node.ancestors().take(12).any(|n| n.id() == panel))
        };
        if passages
            .iter()
            .filter(|p| p.paragraph && p.unlinked && p.text.chars().nth(39).is_some() && inside(p))
            .nth(1)
            .is_some()
        {
            passages.retain(inside);
            h1 = title.split(" | ").next().unwrap_or_default().to_owned();
        }
    }
    // Empty or hidden article shells do not vouch for an unrelated error message.
    let has_story = passages
        .iter()
        .any(|p| p.score > 0 && (p.article.is_some() || p.body.is_some()));
    // Metadata alone never supplies body text. Require independent evidence
    // of substantive visible prose before preferring a smaller article.
    if article_page && !duplicate_heading {
        if let Some((owner, region)) = matched_heading.and_then(headline_article) {
            if passages
                .iter()
                .filter(|p| {
                    p.article == Some(owner)
                        && p.paragraph
                        && p.score > 0
                        && p.unlinked
                        && p.text.chars().nth(59).is_some()
                })
                .nth(1)
                .is_some()
            {
                // Discard only separately headed sibling stories. An article
                // element may hold just the introduction or a nested card.
                // Repeated headed cards can sit inside one outer article.
                // Require the primary heading to carry article semantics.
                let mut cards = HashMap::new();
                if headings.len() > 2
                    && headings.len() <= 64
                    && matched_heading.is_some_and(|h| has_itemprop(h, "headline"))
                {
                    for h in &headings {
                        if Some(*h) == matched_heading
                            || !h.ancestors().take(16).any(|a| a.id() == owner)
                        {
                            continue;
                        }
                        for card in h
                            .ancestors()
                            .take(6)
                            .take_while(|n| n.id() != owner)
                            .filter_map(ElementRef::wrap)
                        {
                            let Some(class) = card.attr("class").filter(|s| !s.trim().is_empty())
                            else {
                                continue;
                            };
                            let mut content = card
                                .descendants()
                                .filter_map(ElementRef::wrap)
                                .filter(|n| matches!(n.value().name(), "p" | "h1"));
                            if content.next() != Some(*h)
                                || content.filter(|n| n.value().name() == "p").nth(1).is_none()
                            {
                                continue;
                            }
                            cards
                                .entry((card.parent().map(|n| n.id()), class))
                                .or_insert_with(HashSet::new)
                                .insert(card.id());
                            break;
                        }
                    }
                }
                let mut peers: HashSet<_> = headings
                    .iter()
                    .filter_map(|h| {
                        h.ancestors()
                            .take(12)
                            .filter_map(ElementRef::wrap)
                            .find(|r| {
                                r.parent() == region.parent()
                                    && *r != region
                                    && matches!(r.value().name(), "article" | "div" | "section")
                            })
                            .map(|r| r.id())
                    })
                    .collect();
                peers.extend(cards.into_values().filter(|ids| ids.len() >= 2).flatten());
                if !peers.is_empty() {
                    if let Some(confirmed) = og_property {
                        h1 = confirmed.to_owned();
                    }
                }
                passages.retain(|p| {
                    if p.article.is_some() && peers.is_empty() {
                        return true;
                    }
                    !doc.tree
                        .get(p.id)
                        .into_iter()
                        .flat_map(|n| n.ancestors().take(12))
                        .filter_map(ElementRef::wrap)
                        .any(|r| {
                            peers.contains(&r.id())
                                || (p.article.is_none()
                                    && (named(r, "legalContent") || named(r, "legal-content")))
                        })
                });
            }
        }
    }
    // A short photo story can be outweighed by the previews below it.
    // Require independent agreement from the visible heading, social title
    // and the lead image or trailing gallery inside the same article.
    if let [h] = headings.as_slice() {
        if matched_heading == Some(*h) && !duplicate_heading {
            if let Some(owner) = h
                .parent()
                .and_then(ElementRef::wrap)
                .filter(|e| e.value().name() == "article")
            {
                let lead = next_element(*h);
                let pictured = lead.is_some_and(|p| {
                    p.value().name() == "p"
                        && p.child_elements().next().is_some_and(|img| {
                            img.value().name() == "img" && img.attr("alt") == og_property
                        })
                }) || story_focus::trailing_gallery(*h, og_property);
                if pictured
                    && passages
                        .iter()
                        .filter(|p| {
                            p.article == Some(owner.id())
                                && p.paragraph
                                && p.score > 0
                                && p.unlinked
                        })
                        .nth(1)
                        .is_some()
                {
                    passages.retain(|p| p.article == Some(owner.id()) && p.paragraph);
                }
            }
        }
    }
    // On a paper summary page the author list, bibliography or license can
    // each outscore the abstract. Prefer its visible prose as a unit.
    if let [section] = paper_abstracts.as_slice() {
        if let Some(summary) = passages.iter().find(|p| {
            p.article.is_some()
                && p.score > 0
                && p.groups.contains(section)
                && doc
                    .tree
                    .get(p.id)
                    .and_then(ElementRef::wrap)
                    .is_some_and(|e| {
                        e.value().name() == "p"
                            || e.value().classes().any(|c| c.ends_with("abstract-body"))
                    })
        }) {
            if passages.iter().all(|p| {
                (p.article.is_none() || p.article == summary.article)
                    && (p.body.is_none() || p.body == summary.body)
            }) {
                passages.retain(|p| p.groups.contains(section));
            }
        }
    }
    if let [schedule] = schedules.as_slice() {
        if passages
            .iter()
            .any(|p| p.body == Some(*schedule) && p.score > 0 && p.text.ends_with(':'))
        {
            passages.retain(|p| p.body == Some(*schedule));
        }
    }
    if let [lead] = video_leads.as_slice() {
        if passages
            .iter()
            .any(|p| p.id == *lead && p.unlinked && p.score > 0 && p.text.chars().nth(59).is_some())
        {
            passages.retain(|p| p.id == *lead);
        }
    }
    if let [heading] = headings.as_slice() {
        competing_panels::article_tab(&mut passages, doc, *heading, &title, url);
    }
    let brief = match headings.as_slice() {
        [h] => layout
            .brief_body(&passages, *h, &title)
            .filter(|_| allow_runs() && layout.permits_recovery()),
        _ => None,
    };
    competing_panels::filter(&mut passages, doc, url);
    let dated = dated_rows::candidate(doc, &passages);
    let mut text = (update_count >= 3)
        .then(|| {
            competing_panels::updates(&passages, doc, url)
                .or_else(|| competing_panels::stream_lead(&passages, doc, url, &headings, &title))
        })
        .flatten()
        .or_else(|| {
            layout_recovery::brief_column(&passages, root, &headings, &title, url)
                .filter(|_| allow_runs() && layout.permits_recovery())
        })
        .unwrap_or_else(|| {
            // Several posts can each have their own publication time. Only
            // a verified live stream takes priority over the page headline.
            let preferred = story_focus::page_article(
                &passages, doc, &headings, &title, segments, url,
            )
            .map(|(owner, headline)| {
                h1 = headline.to_owned();
                owner
            });
            select_body(
                passages,
                &layout,
                retry,
                (article_page && !h1.is_empty()).then_some(&h1),
                preferred,
                matched_heading
                    .filter(|_| article_page && headings.len() == 1)
                    .map(|h| (h, url)),
                segments,
            )
        });
    if let Some(grid) = dated {
        dated_rows::restore(grid, &layout, &mut text, allow_runs);
    }
    if let Some((lead, update)) = brief {
        if !text.contains(&lead) {
            if !text.is_empty() {
                text.insert_str(0, "\n\n");
            }
            text.insert_str(0, &lead);
        }
        if let Some(line) = update.filter(|s| !text.contains(s)) {
            text.push_str("\n\n");
            text.push_str(&line);
        }
    }
    decks::answers(&questions, &mut text, segments);
    decks::restore(
        &headings,
        &summaries,
        description,
        &title,
        &mut text,
        segments,
        &layout,
    );
    remove_app_pitch(&mut text);
    // Some pages put a channel promotion and a breadcrumb after the
    // ownership disclosure. Keep the disclosure and any resumed reporting.
    if let Some((report, tail)) = text.rsplit_once("\n\nCheck out our in-depth ") {
        if report
            .rsplit("\n\n")
            .next()
            .is_some_and(|line| line.starts_with("Disclaimer:"))
            && tail.contains("channels")
            && tail
                .split_once("\n\n")
                .is_none_or(|(_, repeat)| repeat == title || repeat == h1)
        {
            text.truncate(report.len());
        }
    }
    // Require a corroborating server message, not just a headline mentioning an error.
    if !has_story
        && ((title.eq_ignore_ascii_case("Forbidden") && text.contains("HTTP Error 403"))
            || (title.eq_ignore_ascii_case("Access Denied")
                && text.starts_with("You don't have permission to access "))
            || (title.eq_ignore_ascii_case("Attention Required! | Cloudflare")
                && h1.eq_ignore_ascii_case("Sorry, you have been blocked"))
            || (error_wrapper
                && (h1.is_empty() || h1.starts_with("404"))
                && title.to_ascii_lowercase().contains("page not found")))
    {
        text.clear();
    }
    let og = og_property
        .filter(|s| !s.is_empty())
        .or(og_name)
        .unwrap_or_default();
    // A visual banner can replace an H1 in a magazine layout. Use the
    // duplicate heading only to corroborate the complete metadata title,
    // never to introduce text from a hidden element.
    if h1.is_empty()
        && banner_title.is_none()
        && title == og
        && title.split_once(" - ").is_some_and(|(left, right)| {
            left.split_whitespace().nth(2).is_some() && right.contains(": ")
        })
        && root.descendants().filter_map(ElementRef::wrap).any(|e| {
            e.value().name() == "h1"
                && e.child_elements().next().is_none()
                && e.text().any(|t| t.trim() == title)
        })
    {
        h1.clone_from(&title);
    }
    // Some sites put the only heading inside a breadcrumb or video button.
    // Use it to confirm metadata without admitting the control's body text.
    if h1.is_empty()
        && banner_title.is_none()
        && !og.is_empty()
        && (title.contains(['|', '/']) || title.contains(" - "))
    {
        for heading in root
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|h| h.value().name() == "h1")
        {
            let value = visible_heading(heading, segments);
            if value.split_whitespace().nth(2).is_none()
                || !(title.contains(&value)
                    && (value.ends_with(og) || (value == title && og.starts_with(&value))))
            {
                continue;
            }
            if std::iter::once(heading)
                .chain(heading.ancestors().filter_map(ElementRef::wrap))
                .all(|e| {
                    !matches!(
                        e.value().name(),
                        "aside" | "footer" | "template" | "noscript"
                    ) && e.attr("hidden").is_none()
                        && e.attr("aria-hidden") != Some("true")
                        && !e.attr("style").is_some_and(inline_hidden_style)
                        && !access_marker(e)
                })
            {
                h1 = value;
                break;
            }
        }
    }
    if h1.is_empty() {
        if let Some((lead, _)) = title.split_once('_') {
            if lead
                .chars()
                .filter(|c| matches!(c, '一'..='鿿'))
                .nth(7)
                .is_some()
                && headings
                    .iter()
                    .any(|h| visible_heading(*h, segments) == lead)
            {
                h1 = lead.to_owned();
            }
        }
    }
    // Preserve the publisher's spacing when a plain interview heading agrees
    // exactly with metadata. A block label can interrupt a quoted heading,
    // in which case retain the normalized visible copy.
    let og = if headings.len() == 1
        && h1 != og
        && og
            .strip_prefix(['“', '«', '"'])
            .and_then(|s| s.split_once(['”', '»', '"']))
            .is_some_and(|(quote, _)| quote.contains('\u{a0}'))
        && h1.split_whitespace().eq(og.split_whitespace())
        && headings[0]
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|e| e.value().name() == "header")
            .is_some_and(|head| {
                head.ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|e| e.value().name() == "article")
            }) {
        if headings[0].child_elements().next().is_none()
            && headings[0].text().any(|s| s.trim() == og)
        {
            h1 = og.to_owned();
        }
        if h1 == og
            || headings[0]
                .child_elements()
                .any(|e| e.value().name() == "div")
        {
            &h1
        } else {
            og
        }
    } else {
        og
    };
    Article {
        title: headline(
            &title,
            if h1.is_empty() {
                banner_title.unwrap_or_default()
            } else {
                &h1
            },
            og,
        ),
        text,
        publish_date: date::resolve(url, &dates).or_else(|| date::confirmed_url_day(url, root)),
        dates,
        meta_lang,
        language,
    }
}

#[cfg(feature = "python")]
mod binding {
    use super::*;
    use pyo3::prelude::*;
    #[pyfunction(name = "parse")]
    fn extract(
        py: Python<'_>,
        html: String,
        language: String,
    ) -> (String, String, Vec<String>, String) {
        let a = py.allow_threads(move || parse(&html, &language));
        (a.title, a.text, a.dates, a.language)
    }
    #[pyfunction]
    fn parse_article(
        py: Python<'_>,
        html: String,
        url: String,
        language: String,
    ) -> (String, String, Option<String>, String) {
        let a = py.allow_threads(move || parse_with_url(&html, &url, &language));
        (a.title, a.text, a.publish_date, a.language)
    }
    #[pyfunction]
    fn parse_article_with_metadata(
        py: Python<'_>,
        html: String,
        url: String,
        language: String,
    ) -> (String, String, Option<String>, Option<String>) {
        let a = py.allow_threads(move || parse_with_url(&html, &url, &language));
        (a.title, a.text, a.publish_date, a.meta_lang)
    }
    type Fields = (String, String, Option<String>, Option<String>);
    fn fields(a: Article) -> Fields {
        (a.title, a.text, a.publish_date, a.meta_lang)
    }

    #[pyfunction]
    fn inspect_article(
        py: Python<'_>,
        html: String,
        url: String,
        language: String,
    ) -> (Fields, Vec<String>) {
        let report = py.allow_threads(move || inspect(&html, &url, &language));
        (fields(report.article), report.links)
    }

    #[pyfunction]
    fn parse_cached_article(
        py: Python<'_>,
        html: String,
        url: String,
        language: String,
        response_url: String,
        json: String,
    ) -> Fields {
        fields(py.allow_threads(move || {
            parse_with_cache(&html, &url, &language, |key| {
                (key == response_url).then_some(json.as_str())
            })
        }))
    }

    #[pyfunction]
    fn parse_article_response(
        py: Python<'_>,
        json: String,
        url: String,
        language: String,
    ) -> Option<Fields> {
        py.allow_threads(move || parse_response(&json, &url, &language))
            .map(fields)
    }

    /// Read an authorized local archive. May return a restricted section alone.
    #[pyfunction(name = "archived_body")]
    fn read_archive(py: Python<'_>, html: String, title: String) -> Option<String> {
        py.allow_threads(move || archived_body(&html, &title))
    }

    #[pymodule]
    fn emalpha_newspaper(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_function(wrap_pyfunction!(inspect_article, m)?)?;
        m.add_function(wrap_pyfunction!(parse_cached_article, m)?)?;
        m.add_function(wrap_pyfunction!(parse_article_response, m)?)?;
        m.add_function(wrap_pyfunction!(read_archive, m)?)?;
        m.add_function(wrap_pyfunction!(parse_article_with_metadata, m)?)?;
        m.add_function(wrap_pyfunction!(parse_article, m)?)?;
        m.add_function(wrap_pyfunction!(extract, m)?)
    }
}

#[test]
fn linked_headline_ticker_is_not_reporting() {
    let excluded = |html: &str| {
        let doc = Html::parse_fragment(html);
        let node = doc.root_element().child_elements().next().unwrap();
        noise(node, node.attr("class").unwrap(), false, false, None)
    };
    let links = "<a href='/latest'>Latest</a><time>12:15</time><a href='/river'>Flood alert</a>";
    for class in ["news-ticker", "site_ticker compact", "ticker"] {
        assert!(excluded(&format!("<div class='{class}'>{links}</div>")));
    }
    assert!(!excluded(&format!(
        "<div class='market-ticker'>{links}<p>Revenue rose.</p></div>"
    )));
    assert!(!excluded(
        "<div class='ticker'>Markets closed higher.</div>"
    ));
    assert!(!excluded(&format!(
        "<article class='ticker'>{links}</article>"
    )));
}
