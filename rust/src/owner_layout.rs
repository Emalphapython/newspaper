//! Distinguish page furniture from the document it surrounds.
use super::{normalize, open_graph};
use scraper::ElementRef;

// A headline linking out to another page can introduce a recommendation
// even if the link itself was dropped from the scored paragraphs.
pub(super) fn linked_heading(e: ElementRef) -> bool {
    let tag = e.value().name();
    let standalone = matches!(tag, "strong" | "b")
        && !e
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|v| v.value().name() == "p");
    if !(tag == "h1" || super::heading_tag(tag) || standalone) {
        return false;
    }
    let link = |a: ElementRef| {
        a.value().name() == "a" && a.attr("href").is_some_and(|s| !s.starts_with('#'))
    };
    e.descendent_elements().any(link) || e.ancestors().filter_map(ElementRef::wrap).any(link)
}

// Keep the full address and every query value. A CMS can reorder distinct
// query keys in its canonical link. Repeated values must retain their order.
fn post_key(raw: &str) -> (&str, Vec<&str>) {
    let (path, query) = raw.split_once('?').unwrap_or((raw, ""));
    let mut fields: Vec<_> = query.split('&').collect();
    fields.sort_by_key(|field| field.split('=').next());
    (path.strip_suffix('/').unwrap_or(path), fields)
}

fn generated_post_class(token: &str) -> bool {
    let t = token.trim_start_matches('_');
    t.strip_prefix("comment_body_")
        .or_else(|| t.strip_prefix("comment-body-"))
        .is_some_and(|id| {
            id.bytes().any(|b| b.is_ascii_digit()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
        })
}

// When a new recovery depends on visible corroboration, do not infer
// permission from publisher-specific state flags. Check the whole path.
pub(super) fn uncertain_source(e: ElementRef, url: &str) -> bool {
    ["data-post-id", "data-story-id", "data-article-id"]
        .into_iter()
        .any(|key| e.attr(key).is_some())
        || article_conflict(e, url)
}

// An internal publishing ID on the article itself does not contradict
// its exact headline. Replies, visibility and URL conflicts still matter.
pub(super) fn article_conflict(e: ElementRef, url: &str) -> bool {
    super::unrelated_detail(e)
        || super::story_focus::conflicting_context(e, url)
        || matches!(e.value().name(), "dialog" | "details" | "svg")
        || e.value().attrs().any(|(key, value)| match key {
            "style" => {
                let text = value.to_ascii_lowercase();
                text.contains("opacity") || text.contains("content-visibility")
            }
            "data-comment-id" | "data-reply-id" => true,
            _ => key.strip_prefix("data-").is_some_and(|state| {
                state.split(['-', '_']).any(|word| match word {
                    "public" | "accessible" | "published" => !matches!(value, "true" | "1"),
                    "access" | "visibility" => !matches!(value, "free" | "public" | "visible"),
                    "auth" | "login" | "registration" | "hidden" | "private" | "draft"
                    | "deleted" | "members" => !matches!(value, "false" | "0"),
                    _ => false,
                })
            }),
        })
}

pub(super) fn comment_markup(e: ElementRef) -> bool {
    super::has_itemprop(e, "comment")
        || e.attr("itemtype").is_some_and(|s| {
            s.split_ascii_whitespace()
                .any(|t| t.ends_with("/Comment") || t.ends_with("/UserComments"))
        })
}

// Only the post wrapper itself may bear the ambiguous class.
fn excluded_from_post(e: ElementRef, body: ElementRef, url: &str) -> bool {
    static DISCUSSION: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)(?:^|[-_])(?:(?:comments?|repl(?:y|ies))(?:list|thread)?|user[-_]response|metadata|sidebar)(?:$|[-_])").unwrap()
    });
    uncertain_source(e, url)
        || comment_markup(e)
        || (!matches!(e.value().name(), "html" | "body")
            && super::id_or_class(e)
                .flat_map(str::split_ascii_whitespace)
                .any(|t| {
                    !(e == body && generated_post_class(t))
                        && (super::NOISE.is_match(t) || DISCUSSION.is_match(t))
                }))
}

fn post_owners(e: ElementRef<'_>) -> impl Iterator<Item = ElementRef<'_>> {
    let parent = e.parent().and_then(ElementRef::wrap);
    // Allow one layout div per side, never cross from a separate article.
    parent.into_iter().chain(
        parent
            .filter(|n| n.value().name() == "div")
            .and_then(|n| n.parent())
            .and_then(ElementRef::wrap),
    )
}

fn post_line(p: ElementRef) -> String {
    if super::filtered_text(p, |n| n.value().name() == "a").is_empty() {
        return String::new();
    }
    let mut line = String::new();
    for n in p.descendants() {
        if let Some(text) = n.value().as_text() {
            line.push_str(text);
        } else if n.value().as_element().is_some_and(|e| e.name() == "br") {
            line.push(' ');
        }
    }
    normalize(&line)
}

// Some publishing systems reuse a generated comment-body class for the
// original post. Match its visible paragraphs in full against the publisher's
// description. Never emit metadata as a substitute for missing paragraphs.
pub(super) fn corroborated_post(root: ElementRef, url: &str) -> Option<String> {
    use super::embedded;
    // A single scan pairs the first candidate with the nearest earlier h1.
    // Retrying the ancestor walk for every nested reply is quadratic.
    let mut heading = None;
    let body = root.descendants().find_map(|n| {
        if heading.is_some()
            && n.value()
                .as_text()
                .is_some_and(|s| super::interstitial(s.trim()))
        {
            // A deleted post can leave a stale heading above its replies.
            heading = None;
        }
        let e = ElementRef::wrap(n)?;
        if e.value().name() == "h1" {
            heading = Some(e);
        }
        (e.value().name() == "div" && e.value().classes().any(generated_post_class)).then_some(e)
    })?;
    let heading = heading?;
    if !post_owners(body).any(|b| post_owners(heading).any(|h| b == h)) {
        return None;
    }
    let head = root.child_elements().find(|e| e.value().name() == "head")?;
    let meta = |name| embedded::unique_meta(head, url, name);
    let address = meta("og:url")?;
    let key = post_key(address);
    let blocked = |e| excluded_from_post(e, body, address);
    if open_graph(head, "og:type")? != "article"
        || address.is_empty()
        || (!url.is_empty() && address != url)
        || embedded::conflicting_url_with_alias(root, address, |href| post_key(href) == key)
        || embedded::disputed_publication_with(root, address, &["isMembersOnly"])
        || heading
            .descendants()
            .chain(heading.ancestors())
            .chain(body.ancestors())
            .filter_map(ElementRef::wrap)
            .any(|n| (n.value().name() == "a" && n.attr("href") != Some(address)) || blocked(n))
        || blocked(body)
    {
        return None;
    }
    let title = meta("og:title")?;
    let heading = normalize(&heading.text().collect::<String>());
    let suffix = title.strip_prefix(&heading)?;
    if heading.is_empty()
        || (!suffix.is_empty()
            && (heading.chars().nth(5).is_none()
                || ![" : ", " - ", " | "].iter().any(|s| suffix.starts_with(s))))
    {
        return None;
    }

    let description = meta("og:description")?;
    let mut lines = Vec::new();
    for node in body
        .child_elements()
        .filter(|n| matches!(n.value().name(), "p" | "blockquote"))
    {
        if node.descendants().filter_map(ElementRef::wrap).any(blocked) {
            continue;
        }
        let mut quoted = node
            .child_elements()
            .filter(|p| p.value().name() == "p")
            .peekable();
        if quoted.peek().is_some() {
            lines.extend(quoted.map(post_line));
        } else {
            lines.push(post_line(node));
        }
    }
    lines.retain(|s| !s.is_empty());
    let mut prose = lines.iter().filter(|s| s.chars().nth(39).is_some());
    let first = prose.next()?;
    (prose.any(|s| s != first)
        && lines
            .iter()
            .flat_map(|s| s.split_whitespace().flat_map(str::chars))
            .eq(description.split_whitespace().flat_map(str::chars)))
    .then(|| lines.join("\n\n"))
}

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
