//! Distinguish page furniture from the document it surrounds.
use super::{normalize, open_graph, LazyLock, Regex};
use scraper::ElementRef;

// Distinguish a whole-page layout from the controls it contains. Require
// one matching headline, then either a complete page frame or independent
// evidence of the lead. Visibility rules still apply to each child.
pub(super) fn story_layout(e: ElementRef, token: &str) -> bool {
    if !matches!(e.value().name(), "section" | "div") {
        return false;
    }
    let outer = e.value().name() == "div"
        && e.ancestors()
            .filter_map(ElementRef::wrap)
            .take(2)
            .take_while(|p| matches!(p.value().name(), "div" | "body"))
            .any(|p| p.value().name() == "body");
    if token == "navigation" {
        if !outer || !e.child_elements().any(|n| n.value().name() == "main") {
            return false;
        }
    } else {
        let rest = token
            .strip_suffix("-menu")
            .or_else(|| token.strip_suffix("_menu"))
            .or_else(|| token.strip_prefix("menu-"))
            .or_else(|| token.strip_prefix("menu_"))
            .or_else(|| token.strip_prefix("footer-").filter(|_| outer));
        if !rest
            .is_some_and(|s| !s.is_empty() && !super::NOISE.is_match(s.trim_start_matches("menu-")))
            || e.attr("role")
                .is_some_and(|r| !matches!(r, "main" | "article" | "region"))
        {
            return false;
        }
    }
    if !outer
        && (!e
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| matches!(p.value().name(), "main" | "article"))
            || e.descendent_elements().any(|n| {
                matches!(
                    n.value().name(),
                    "nav" | "form" | "aside" | "article" | "li"
                )
            }))
    {
        return false;
    }
    if !e.descendent_elements().any(|n| n.value().name() == "h1") {
        return false;
    }
    let Some(root) = e.ancestors().filter_map(ElementRef::wrap).last() else {
        return false;
    };
    let Some(title) = open_graph(root, "og:title") else {
        return false;
    };
    let mut headings = root
        .descendent_elements()
        .filter(|h| h.value().name() == "h1");
    let Some(h) = headings.next() else {
        return false;
    };
    if headings.next().is_some()
        || !h.ancestors().any(|a| a.id() == e.id())
        || super::hidden(h, true, &Default::default(), false, false)
        || h.ancestors()
            .filter_map(ElementRef::wrap)
            .take_while(|a| *a != e)
            .any(super::unrelated_detail)
        || super::article_access(e, None) == Some(false)
    {
        return false;
    }
    let headline = |s: &str| {
        super::title_key(if outer {
            s
        } else {
            s.split_once(" - ").map_or(s, |(_, t)| t)
        })
    };
    let key = headline(title);
    if key.chars().nth(24).is_none()
        || key != headline(&normalize(&h.text().collect::<String>()))
        || outer && open_graph(root, "og:type") != Some("article")
    {
        return false;
    }
    if token == "navigation" {
        let mut mains = e.child_elements().filter(|n| n.value().name() == "main");
        return mains
            .next()
            .is_some_and(|main| h.ancestors().any(|p| p.id() == main.id()))
            && mains.next().is_none()
            && e.child_elements().any(|n| n.value().name() == "header")
            && e.child_elements().any(|n| n.value().name() == "footer");
    }
    corroborated_prose(e, root, h, outer)
}

fn corroborated_prose(e: ElementRef, root: ElementRef, h: ElementRef, outer: bool) -> bool {
    let Some(description) = root
        .descendent_elements()
        .find(|n| n.value().name() == "meta" && n.attr("name") == Some("description"))
        .and_then(|n| n.attr("content"))
        .or_else(|| open_graph(root, "og:description"))
    else {
        return false;
    };
    let key = |s: &str| super::title_key(s).replace(' ', "");
    let intro = key(description);
    if intro.chars().nth(49).is_none() {
        return false;
    }
    if outer {
        let mut opening = String::new();
        let mut count = 0;
        for p in
            e.descendent_elements()
                .skip_while(|x| *x != h)
                .filter(|p| p.value().name() == "p")
                .take(16)
                .filter(|p| {
                    !super::hidden_control(*p)
                        && !p.ancestors().filter_map(ElementRef::wrap).any(|a| {
                            matches!(a.value().name(), "nav" | "aside" | "footer" | "form")
                        })
                })
        {
            let line = key(&p.text().collect::<String>());
            count += usize::from(line.chars().nth(49).is_some());
            opening.push_str(&line);
        }
        return count >= 2 && opening.contains(&intro.chars().take(50).collect::<String>());
    }
    let mut prose = e.descendent_elements().filter(|p| {
        p.value().name() == "p"
            && !p.descendent_elements().any(|n| n.value().name() == "a")
            && p.text().flat_map(str::chars).nth(69).is_some()
    });
    let Some(first) = prose.next() else {
        return false;
    };
    key(&first.text().collect::<String>()).starts_with(&intro)
        && prose.any(|p| p.parent() == first.parent())
}

// An isolated paywall may contain a second story. In a reading column,
// the same class can wrap the visible text itself. The ordinary access
// checks still run for each paragraph, including any gated continuation.
pub(super) fn separate_panel(
    e: ElementRef,
    attrs: &super::VisibilityAttrs,
    streamed: bool,
) -> bool {
    let tag = e.value().name();
    if !matches!(tag, "div" | "main" | "article") {
        return false;
    }
    [attrs.id, attrs.class]
        .into_iter()
        .flatten()
        .flat_map(str::split_ascii_whitespace)
        .any(|v| match v {
            "premium" => true,
            "widget" | "recommended" | "teaser" => e
                .child_elements()
                .any(|c| matches!(c.value().name(), "main" | "article")),
            "paywall" if !streamed => {
                if tag == "main" || attrs.id == Some("paywall") {
                    return true;
                }
                let in_column = e
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|a| matches!(a.value().name(), "article" | "main" | "section"));
                let preview = tag == "article"
                    && e.child_elements().any(|h| h.value().name() == "h1")
                    && e.child_elements().any(|p| p.value().name() == "p");
                !in_column && !preview
            }
            _ => false,
        })
}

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

// Conflicting ownership and access declarations matter even when
// the text itself is an exact match for the page metadata.
pub(super) fn disputed_report(e: ElementRef, url: &str) -> bool {
    uncertain_source(e, url) || disputed_region(e, url)
}

// Used for the slot itself, whose tag would otherwise be excluded as
// inert. Descendants still go through all the ordinary source checks.
pub(super) fn disputed_slot(e: ElementRef, url: &str) -> bool {
    conflicting_attributes(e, url) || disputed_region(e, url)
}

// Independent metadata or postback records may have a different
// owner from the surrounding page, even when the headings agree.
pub(super) fn conflicting_record(e: ElementRef, url: &str) -> bool {
    declared_conflict(e)
        || disputed_region(e, url)
        || e.attr("data-post-url").is_some_and(|value| value != url)
}

fn disputed_region(e: ElementRef, url: &str) -> bool {
    comment_markup(e)
        || ["data-story-url", "data-article-url"]
            .iter()
            .any(|key| e.attr(key).is_some_and(|s| s != url))
}

// An internal publishing ID on the article itself does not contradict
// its exact headline. Replies, visibility and URL conflicts still matter.
pub(super) fn article_conflict(e: ElementRef, url: &str) -> bool {
    super::unrelated_detail(e) || conflicting_attributes(e, url)
}

fn conflicting_attributes(e: ElementRef, url: &str) -> bool {
    super::story_focus::conflicting_context(e, url)
        || matches!(e.value().name(), "dialog" | "details" | "svg")
        || e.attr("style").is_some_and(|style| {
            let text = style.to_ascii_lowercase();
            text.contains("opacity") || text.contains("content-visibility")
        })
        || declared_conflict(e)
}

pub(super) fn declared_conflict(e: ElementRef) -> bool {
    e.value().attrs().any(|(key, value)| match key {
        "data-comment-id" | "data-reply-id" => true,
        "data-requires-subscription" => {
            value.trim().eq_ignore_ascii_case("true") || value.trim() == "1"
        }
        "data-visible" => value.trim().eq_ignore_ascii_case("false") || value.trim() == "0",
        "data-publication-status" => ["draft", "private", "deleted", "unpublished"]
            .iter()
            .any(|v| value.trim().eq_ignore_ascii_case(v)),
        _ => key.strip_prefix("data-").is_some_and(|state| {
            state.split(['-', '_']).any(|word| match word {
                "public" | "accessible" | "published" => !matches!(value, "true" | "1"),
                "access" | "visibility" => !matches!(value, "free" | "public" | "visible"),
                "auth" | "login" | "registration" | "hidden" | "private" | "draft" | "deleted"
                | "members" | "unpublished" => !matches!(value, "false" | "0"),
                _ => false,
            })
        }),
    })
}

// A date or measured value removed from its original layout must
// still describe the current, public version of the report.
pub(super) fn disputed_row(n: ElementRef, url: &str) -> bool {
    disputed_data(n, url)
        || super::id_or_class(n).any(|s| super::NOISE.is_match(s))
        || n.attr("style")
            .is_some_and(|s| s.to_ascii_lowercase().contains("position"))
}

// An isolated price next to a named company is not sufficient evidence
// of ownership. The caller must match the caption and the signed value.
pub(super) fn disputed_data(n: ElementRef, url: &str) -> bool {
    static OTHER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)(?:^|[-_\s])(?:stale|archived?|deleted|withdrawn|old|superseded|expired|",
            r"removed|correction|outdated|unrelated|sidebar|sponsored)(?:$|[-_\s])"
        ))
        .unwrap()
    });
    disputed_report(n, url)
        || super::story_focus::ambiguous_inline(n)
        || n.attr("aria-label").is_some()
        || n.attr("itemprop") == Some("relatedLink")
        || matches!(
            n.attr("role"),
            Some("feed" | "comment" | "tabpanel" | "article")
        )
        || n.attr("data-url").is_some_and(|v| v != url)
        || n.attr("data-post-url").is_some_and(|v| v != url)
        || n.attr("data-href").is_some()
        || n.attr("data-sponsor").is_some()
        || n.attr("style").is_some_and(masked)
        || super::id_or_class(n).any(|s| OTHER.is_match(s))
        || n.value()
            .attrs()
            .any(|(k, v)| k.starts_with("data-") && (OTHER.is_match(k) || OTHER.is_match(v)))
}

fn masked(style: &str) -> bool {
    static MASK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)clip|filter|overflow\s*:|transparent|transform|text-indent|",
            r"\border\s*:|reverse|#[a-f0-9]{6}00\b|",
            r"font(?:-size)?\s*:\s*0(?:\.0+)?(?:px|em|rem|%)?(?:[\s;!]|$)"
        ))
        .unwrap()
    });
    MASK.is_match(style)
}

// A sign, unit or date can be supplied by CSS and absent from the DOM.
pub(super) fn generated_labels(root: ElementRef) -> bool {
    static GENERATED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i):(?:before|after)\b[^{]*\{[^{}]*\bcontent\s*:").unwrap());
    root.descendent_elements()
        .any(|n| n.value().name() == "style" && n.text().any(|s| GENERATED.is_match(s)))
}

// A deleted word can be styled in the head or in the editor itself.
// Check local declarations only for the small region about to be added.
// Bound both the selector size and the total number of matches attempted.
pub(super) fn styled_edit(root: ElementRef, region: &[ElementRef]) -> bool {
    let mut budget = 131072_usize;
    for sheet in root
        .descendent_elements()
        .filter(|n| n.value().name() == "style")
    {
        for (selector, rule) in sheet
            .text()
            .flat_map(|s| s.split('}'))
            .filter_map(|r| r.rsplit_once('{'))
        {
            if !super::inline_hidden_style(rule)
                && !rule.to_ascii_lowercase().contains("line-through")
            {
                continue;
            }
            let mut selector = selector.trim();
            while let Some(comment) = selector.strip_prefix("/*") {
                let Some((_, rest)) = comment.split_once("*/") else {
                    return true;
                };
                selector = rest.trim_start();
            }
            budget = budget.saturating_sub(region.len());
            if budget == 0
                || selector.len() > 512
                || selector.split_ascii_whitespace().nth(16).is_some()
                || scraper::Selector::parse(selector)
                    .is_ok_and(|rule| region.iter().any(|e| rule.matches(e)))
            {
                return true;
            }
        }
    }
    false
}

// A measured figure can be changed by superscript or a generated sign.
// A public preview may be suppressed by a late stylesheet. Do not require
// every selector in the stylesheet to apply to the proposed text.
enum Region {
    ReadingColumn,
    Measurement,
    Header,
}

pub(super) fn styled_column(root: ElementRef, region: &[ElementRef]) -> bool {
    uncertain_display(root, region, Region::ReadingColumn)
}

// A desktop article can be hidden on small screens. Ignore only simple
// width queries known to be false at a representative desktop width.
// Unknown conditions and nested selectors keep the normal checks.
fn narrow_screen(query: &str) -> bool {
    static MAX_WIDTH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)^@media\s*(?:(?:all|screen)\s+and\s*)?",
            r"(?:\(\s*min-width\s*:\s*0(?:px)?\s*\)\s*and\s*)?",
            r"\(\s*max-width\s*:\s*([0-9]+)px\s*\)$"
        ))
        .unwrap()
    });
    MAX_WIDTH
        .captures(query)
        .and_then(|m| m[1].parse::<u32>().ok())
        .is_some_and(|max| max < 1280)
}

pub(super) fn styled_header(root: ElementRef, region: &[ElementRef]) -> bool {
    uncertain_display(root, region, Region::Header)
}

pub(super) fn styled_measurement(root: ElementRef, region: &[ElementRef]) -> bool {
    uncertain_display(root, region, Region::Measurement)
}

fn obscured(style: &str) -> bool {
    // A theme can declare its entire palette on :root. A transparent
    // background or an unused custom property does not hide the text.
    let lower = style.to_ascii_lowercase();
    lower.split(';').any(|declaration| {
        let Some((name, value)) = declaration.split_once(':') else {
            return false;
        };
        let v = value.trim().trim_end_matches("!important").trim_end();
        match name.trim() {
            "opacity" | "scale" => !matches!(v, "1" | "1.0" | "100%"),
            "visibility" => v == "collapse" || v.starts_with("var("),
            "display" => v.starts_with("var("),
            "content-visibility" => !matches!(v, "visible" | "auto"),
            "left" | "right" | "top" | "bottom" | "inset" => v.starts_with('-'),
            "vertical-align" => !matches!(
                v,
                "middle" | "top" | "bottom" | "baseline" | "inherit" | "initial"
            ),
            "transform" | "filter" | "clip-path" => !matches!(v, "none" | "initial"),
            "overflow" | "overflow-y" => matches!(v, "hidden" | "clip"),
            "color" if v.starts_with('#') && v.len() == 5 => v.ends_with('0'),
            "color" if v.starts_with("rgba(") || v.starts_with("hsla(") => v
                .trim_end_matches(')')
                .rsplit([',', '/'])
                .next()
                .is_some_and(|alpha| alpha.trim().trim_end_matches('%').parse::<f64>() == Ok(0.)),
            // A small positive first-line indent is ordinary typesetting.
            // Reject offsets that could move text out of the visible column.
            "text-indent" => !v
                .strip_suffix("em")
                .and_then(|n| n.parse::<f64>().ok())
                .is_some_and(|n| (0.0..=3.0).contains(&n)),
            "color" | "font" | "font-size" | "order" | "clip" | "flex-direction" => {
                masked(declaration)
            }
            _ => false,
        }
    })
}

// A pseudo-class the selector parser doesn't support (e.g. :hover)
// must not suppress other, independent members of a comma-separated list.
fn affects(selector: &str, region: &[ElementRef], generated: bool) -> bool {
    static PSEUDO: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)::?(?:before|after)\b").unwrap());
    let selector = selector.trim().trim_start_matches('&').trim_start();
    let matches = |s: &str| {
        scraper::Selector::parse(s)
            .ok()
            .map(|rule| region.iter().any(|e| rule.matches(e)))
    };
    if !generated {
        if let Some(hit) = matches(selector) {
            return hit;
        }
    }
    selector.split(',').any(|s| {
        if generated {
            let Some(p) = PSEUDO.find(s) else {
                return false;
            };
            return matches(&s[..p.start()]).unwrap_or(true);
        }
        let base = s.split_once(":lang(").map_or(s, |(base, _)| base);
        matches(base).unwrap_or(false)
    })
}

fn uncertain_display(root: ElementRef, region: &[ElementRef], kind: Region) -> bool {
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").unwrap());
    static CONTENT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(?:^|;)\s*content\s*:").unwrap());
    if region.iter().any(|n| {
        n.attr("style").is_some_and(|s| {
            obscured(&COMMENT.replace_all(s, " "))
                || s.to_ascii_lowercase().contains("line-through")
        })
    }) {
        return true;
    }
    let mut budget = 131072_usize;
    for sheet in root
        .descendent_elements()
        .filter(|n| n.value().name() == "style")
        .flat_map(|n| n.text())
    {
        let sheet = COMMENT.replace_all(sheet, " ");
        // Retain the parent selector for declarations on either side
        // of a nested rule, including @media and @layer blocks.
        let mut stack = Vec::new();
        for part in sheet.split_inclusive(['{', '}']) {
            let (selector, rule) = if let Some(prefix) = part.strip_suffix('{') {
                if stack.len() >= 32 {
                    return true;
                }
                let parent = stack.last().copied();
                let (props, name) = prefix.rsplit_once(';').unwrap_or(("", prefix));
                stack.push(name.trim());
                (parent, props)
            } else {
                (stack.pop(), part.trim_end_matches('}'))
            };
            let Some(selector) = selector.filter(|s| !s.starts_with('@')) else {
                continue;
            };
            if rule.is_empty()
                || matches!(kind, Region::ReadingColumn)
                    && matches!(stack.as_slice(), [query] if narrow_screen(query))
            {
                continue;
            }
            let generated = matches!(kind, Region::Measurement) && CONTENT.is_match(rule);
            let hides = super::inline_hidden_style(rule)
                || rule.to_ascii_lowercase().contains("line-through")
                || obscured(rule);
            if !hides && !generated {
                continue;
            }
            let over_limit =
                |s: &str| s.len() > 512 || s.split_ascii_whitespace().nth(16).is_some();
            if selector.len() > 1024
                || (over_limit(selector) && selector.split(',').any(over_limit))
            {
                return true;
            }
            budget = budget.saturating_sub(region.len() * (1 + selector.matches(',').count()));
            if budget == 0
                || selector.to_ascii_lowercase().contains(":has(")
                || (hides && affects(selector, region, false))
                || (generated && affects(selector, region, true))
            {
                return true;
            }
        }
    }
    false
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

// A rights footer can be the only paragraph in the print version of a
// page. Do not treat a responsive paragraph, or a report about copyright,
// as a legal notice simply because it uses a visibility utility.
pub(super) fn print_notice(e: ElementRef, class: &str) -> bool {
    class.contains("print:")
        && super::named(e, "hidden")
        && super::named(e, "print:block")
        && !class.split_ascii_whitespace().any(|s| {
            s.split_once(':').is_some_and(|(media, display)| {
                media != "print" && matches!(display, "block" | "inline" | "flex" | "grid")
            })
        })
        && e.text().find(|s| !s.trim().is_empty()).is_some_and(|s| {
            let start = s.trim_start();
            start.starts_with("Copyright ©") || start.starts_with('©')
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
