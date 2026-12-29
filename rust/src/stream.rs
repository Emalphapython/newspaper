//! Completed server-rendered boundaries, including shells with a short summary.
use super::{
    article_access, embedded, hidden, id_or_class, named, normalize, owner_layout, parse_document,
    RESTRICTED,
};
use ego_tree::{iter::Edge, NodeId};
use regex::Regex;
use scraper::{ElementRef, Html};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

// A completed main boundary may contain premium *links* next to free prose.
// Restrict this path to one URL-bound article and its direct text panels.
// Never pass the rest of the nested segment to the generic extractor.
fn public_panels(doc: &Html, html: &str, url: &str, previous: &str) -> Option<(String, String)> {
    if url.is_empty() || !html.contains("ob-article-body") {
        return None;
    }
    // A recommendation flag can only be discounted on a link to a
    // different article. A bare flag or a flag on the current URL vetoes it.
    static DENIED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)paywall|(?:subscriber|member)s?.only|isAccessibleForFree.{1,12}(?:false|0)|premium.{1,8}(?:true|paid|locked|subscriber)|premium[^a-z0-9-]{1,8}1\b").unwrap()
    });
    if doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .any(|e| e.value().name() == "meta" && premium_attribute(e))
    {
        return None;
    }
    for flag in DENIED.find_iter(html).chain(ACCESS.find_iter(html)) {
        if !matches!(
            flag.as_str(),
            r#"isPremium\":true"# | r#"Premium\":true"# | r#"premium\":true"#
        ) {
            return None;
        }
        let prefix = &html[..flag.start()];
        let mut start = prefix.len().saturating_sub(4096);
        while !prefix.is_char_boundary(start) {
            start += 1;
        }
        let record = &prefix[start..];
        let link = record.rsplit_once('{')?.1;
        if link.contains('}') || !link.contains(r#"\"title\":"#) {
            return None;
        }
        let path = link.split_once(r#"\"url\":\""#)?.1.split_once(r#"\""#)?.0;
        // Query strings, fragments and trailing slashes do not establish
        // a separate story. Reject ambiguous relative paths.
        let path = path.split(['?', '#']).next()?.trim_end_matches('/');
        let current = url.split(['?', '#']).next()?.trim_end_matches('/');
        if !path.starts_with('/')
            || path.contains("//")
            || path.contains(['%', '\\'])
            || path.split('/').any(|part| matches!(part, "." | ".."))
            || current.ends_with(path)
        {
            return None;
        }
    }
    let root = doc.root_element();
    let mut bodies = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.attr("id") == Some("ob-article-body"));
    let body = bodies.next()?;
    if bodies.next().is_some() {
        return None;
    }
    let mut slots = HashMap::new();
    let segments = completed_segments(doc, &mut slots);
    let segment = body
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|a| a.attr("hidden").is_some())?;
    let dest = doc.tree.get(*slots.get(segment.attr("id")?)?)?;
    let main = dest
        .parent()
        .and_then(ElementRef::wrap)
        .filter(|e| e.value().name() == "main")?;
    let mut headings = main
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "h1");
    let heading = headings.next()?;
    let title = super::visible_heading(heading, &segments);
    if title.is_empty()
        || headings.next().is_some()
        || super::article_declaration(body, |a| {
            a["isAccessibleForFree"] == true
                && a.get("hasPart").is_none()
                && a["url"] == url
                && a["headline"]
                    .as_str()
                    .is_some_and(|h| normalize(h) == title)
        }) != Some(true)
    {
        return None;
    }
    let blocked = |e: ElementRef| {
        super::access_marker(e)
            || premium_attribute(e)
            || hidden(e, true, &segments, false, false)
            || id_or_class(e).any(|c| RESTRICTED.is_match(c))
    };
    if std::iter::once(heading)
        .chain(heading.ancestors().filter_map(ElementRef::wrap))
        .any(blocked)
        || std::iter::once(body)
            .chain(body.ancestors().filter_map(ElementRef::wrap))
            .any(blocked)
    {
        return None;
    }
    let mut children = body.child_elements();
    let lead = children.next()?;
    let panels = children.next()?;
    if lead.descendants().filter_map(ElementRef::wrap).any(blocked)
        || blocked(panels)
        || lead.value().name() != "span"
        || !named(panels, "contents")
    {
        return None;
    }
    let deck = super::visible_heading(lead, &segments);
    if deck.is_empty()
        || super::open_graph(root, "og:description")?
            .split_whitespace()
            .ne(deck.split_whitespace())
    {
        return None;
    }
    let mut lines = vec![deck];
    for block in panels
        .child_elements()
        .filter(|b| b.value().classes().any(|c| c.ends_with("_body-text")))
    {
        if blocked(block) {
            return None;
        }
        for p in block
            .child_elements()
            .filter(|p| matches!(p.value().name(), "p" | "h2" | "h3"))
        {
            if p.descendants().filter_map(ElementRef::wrap).any(blocked) {
                continue;
            }
            let line = super::visible_heading(p, &segments);
            if !line.is_empty() {
                lines.push(line);
            }
        }
    }
    if lines.len() < 3 {
        return None;
    }
    // A lead photo can be the only visible paragraph before the streamed
    // body arrives. Preserve it only if the image confirms the previous text.
    if !previous.is_empty()
        && !lines.iter().any(|line| line.contains(previous))
        && main.descendants().filter_map(ElementRef::wrap).any(|img| {
            img.value().name() == "img"
                && img
                    .attr("alt")
                    .is_some_and(|alt| normalize(alt) == previous)
                && !std::iter::once(img)
                    .chain(img.ancestors().filter_map(ElementRef::wrap))
                    .any(blocked)
        })
    {
        lines.insert(0, previous.to_owned());
    }
    Some((title, lines.join("\n\n")))
}

pub(super) fn extract(
    doc: &Html,
    html: &str,
    url: &str,
    language: &str,
    previous: &str,
) -> Option<(String, String)> {
    let mut slots = HashMap::new();
    if NUMERIC.is_match(html) {
        return None;
    }
    let access = stream_access(doc, html, url);
    if matches!(access, StreamAccess::Restricted) {
        return public_panels(doc, html, url, previous);
    }
    let segments = completed_segments(doc, &mut slots);
    if segments.is_empty() {
        return None;
    }
    let ordered = place_slots(doc, &slots);
    let visible = ordered.as_ref().unwrap_or(doc);
    let article = parse_document(visible, url, language, &segments, false);
    let story = article.text;
    // Only $RS insertions require a substantial body. An ordinary $RC
    // boundary may contain a short standalone bulletin.
    let has_insertions = slots.values().any(|id| {
        doc.tree
            .get(*id)
            .and_then(ElementRef::wrap)
            .and_then(|v| v.attr("id"))
            .is_some_and(|id| id.starts_with("P:"))
    });
    if story.is_empty() || (has_insertions && story.chars().nth(49).is_none()) {
        return None;
    }
    if matches!(access, StreamAccess::AdLabel)
        && (embedded::disputed_publication(visible.root_element(), url)
            || !verified_column(visible.root_element(), &segments, url, &story, None))
    {
        return None;
    }
    // A busy main's own status label is only a placeholder for its
    // completed boundary, regardless of the page language.
    if !previous.is_empty()
        && !completes_story(visible, &segments, previous, &story, url)
        && !slots.values().any(|id| {
            doc.tree
                .get(*id)
                .and_then(ElementRef::wrap)
                .and_then(super::next_element)
                .is_some_and(|main| {
                    main.value().name() == "main"
                        && main.attr("aria-busy") == Some("true")
                        && main.attr("aria-label") == Some(previous)
                        && main.child_elements().any(|p| {
                            p.attr("role") == Some("status")
                                && normalize(&p.text().collect::<String>()) == previous
                        })
                })
        })
    {
        return None;
    }
    let mut video = false;
    let mut website = false;
    let mut description = None;
    for meta in visible
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "meta")
    {
        match (meta.attr("property"), meta.attr("content")) {
            (Some("og:type"), Some("website")) => website = true,
            (Some("og:type"), Some("video.other")) => video = true,
            (Some("og:description"), value) => description = value,
            _ => {}
        }
    }
    // Video pages can include a written report. The page description must
    // corroborate the prose. Never substitute metadata for missing paragraphs.
    if video
        && !description.is_some_and(|v| {
            v.chars().nth(49).is_some() && story.contains(&v.chars().take(32).collect::<String>())
        })
    {
        return None;
    }
    if website && !website_story(visible, &segments, url, &article.title, &story) {
        // Descriptions repeated in a site footer do not identify a story.
        let lead = description
            .filter(|d| d.chars().nth(119).is_some())
            .map(|d| d.chars().take(120).collect::<String>())?;
        if story.contains(&lead)
            && visible
                .root_element()
                .descendants()
                .filter_map(ElementRef::wrap)
                .any(|e| {
                    named(e, "prose")
                        && e.ancestors()
                            .filter_map(ElementRef::wrap)
                            .any(|p| p.value().name() == "main")
                        && e.text().collect::<String>().contains(&lead)
                })
        {
            return Some((article.title, story));
        }
        return None;
    }
    Some((article.title, story))
}

fn containing_segment(e: ElementRef, segments: &HashSet<&str>) -> Option<NodeId> {
    e.ancestors()
        .filter_map(ElementRef::wrap)
        .find(|v| v.attr("id").is_some_and(|id| segments.contains(id)))
        .map(|v| v.id())
}

// A summary, byline or footer may win before the story arrives. Require
// substantial paragraphs in a completed segment and an article page. A
// separate visible article must never be displaced by another story.
fn completes_story(
    doc: &Html,
    segments: &HashSet<&str>,
    previous: &str,
    story: &str,
    url: &str,
) -> bool {
    if story.len() <= previous.len() * 2 {
        return false;
    }
    let mut page = false;
    // Only a completed, published article can supply plain div paragraphs.
    let disputed =
        std::cell::LazyCell::new(|| super::embedded::disputed_publication(doc.root_element(), url));
    let mut paragraphs = 0;
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
    {
        match e.value().name() {
            "meta"
                if e.attr("property") == Some("og:type")
                    && e.attr("content") == Some("article") =>
            {
                page = true
            }
            _ if e.value().name() == "article" || super::article_body(e) => {
                // A teaser repeated inside a fully linked recommendation
                // is not an independent article competing with this story.
                if e.parent().and_then(ElementRef::wrap).is_some_and(|a| {
                    a.value().name() == "a" && a.attr("href").is_some_and(|s| !s.is_empty())
                }) {
                    continue;
                }
                // Existing stories can use divs, lists or raw text. A different
                // boundary cannot replace an independent visible story.
                if containing_segment(e, segments).is_none()
                    && e.text().map(str::trim).any(|part| {
                        part.chars().nth(11).is_some()
                            && previous.contains(part)
                            && !story.contains(part)
                    })
                    && !e
                        .descendants()
                        .filter_map(ElementRef::wrap)
                        .any(|v| v.attr("id").is_some_and(|id| segments.contains(id)))
                {
                    return false;
                }
            }
            "p" | "div" if paragraphs < 2 => {
                // Some editors output one text-only div per paragraph.
                // Nested containers would double-count a single passage.
                let div = e.value().name() == "div";
                if div && e.child_elements().next().is_some() {
                    continue;
                }
                let text = normalize(&e.text().collect::<String>());
                if text.chars().nth(79).is_some()
                    && story.contains(&text)
                    && (!div || (!*disputed && plain_article_line(e, url)))
                    && containing_segment(e, segments).is_some()
                {
                    paragraphs += 1;
                }
            }
            _ => {}
        }
    }
    page && paragraphs >= 2
}

fn plain_article_line(e: ElementRef, url: &str) -> bool {
    let mut article = false;
    for n in e.ancestors().filter_map(ElementRef::wrap).chain([e]) {
        if named(n, "hidden")
            || super::noneditorial_detail(n)
            || super::embedded::conflicting_region(n, url)
        {
            return false;
        }
        article |= n.value().name() == "article";
    }
    article
}

// Restore insertion order without executing scripts. Move only top-level
// stream containers, never a node into its own descendant.
fn place_slots(doc: &Html, slots: &HashMap<&str, NodeId>) -> Option<Html> {
    let mut ordered = doc.clone();
    let body = doc
        .root_element()
        .child_elements()
        .find(|e| e.value().name() == "body")?;
    for child in body
        .child_elements()
        .filter(|e| e.value().name() == "div" && e.attr("hidden").is_some())
    {
        let Some(&dest) = child.attr("id").and_then(|s| slots.get(s)) else {
            continue;
        };
        if ordered
            .tree
            .get(dest)?
            .ancestors()
            .take(256)
            .any(|a| a.id() == child.id())
            || !ordered
                .tree
                .get(dest)?
                .ancestors()
                .take(256)
                .any(|a| a.id() == body.id())
        {
            continue;
        }
        // React replaces the temporary article inside a completed boundary.
        // Keep independent siblings and malformed or nested boundaries intact.
        let marker = doc.tree.get(dest)?;
        if ElementRef::wrap(marker)
            .and_then(|e| e.attr("id"))
            .is_some_and(|id| id.starts_with("B:"))
        {
            let mut siblings = marker
                .next_siblings()
                .filter(|n| !n.value().as_text().is_some_and(|t| t.trim().is_empty()));
            if let Some(article) = siblings
                .next()
                .and_then(ElementRef::wrap)
                .filter(|e| e.value().name() == "article")
            {
                if siblings
                    .next()
                    .is_some_and(|n| n.value().as_comment().is_some_and(|s| &**s == "/$"))
                    && article.child_elements().count() == 1
                    && article.child_elements().any(|n| n.value().name() == "p")
                {
                    ordered.tree.get_mut(article.id())?.detach();
                }
            }
        }
        ordered.tree.get_mut(dest)?.insert_id_before(child.id());
    }
    Some(ordered)
}

static WALL: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)paywall").unwrap());

// A completed, explicitly public article may be followed by paid headlines.
// Account for every positive access flag, so a second lock on the story
// itself or an ambiguous payload still vetoes recovery.
pub(super) fn only_listing_locks(doc: &Html, html: &str, flags: &Regex) -> bool {
    if !html.contains("boundaryType")
        || !html.contains("isLocked")
        || !html.contains("isAccessibleForFree")
        || !free_stream(doc, html)
    {
        return false;
    }
    let mut count = 0;
    for script in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| {
            e.value().name() == "script" && e.attr("src").is_none() && e.attr("type").is_none()
        })
    {
        let Some(code) = script
            .text()
            .next()
            .filter(|s| s.contains("boundaryType") && s.len() <= 256 * 1024)
        else {
            continue;
        };
        let Some(raw) = code
            .trim()
            .strip_prefix("self.__next_f.push([1,")
            .and_then(|s| s.strip_suffix("])"))
        else {
            continue;
        };
        let Ok(wire) = serde_json::from_str::<String>(raw) else {
            continue;
        };
        for line in wire.lines().filter(|s| s.contains("boundaryType")) {
            let Some((_, row)) = line.split_once(':') else {
                continue;
            };
            let Ok(node) = serde_json::from_str::<serde_json::Value>(row) else {
                continue;
            };
            let props = &node[3];
            if node[0] != "$"
                || !props["boundaryType"]
                    .as_str()
                    .is_some_and(|s| s.ends_with("-list"))
            {
                continue;
            }
            if let Some(items) = props["children"][3]["items"].as_array() {
                count += items
                    .iter()
                    .filter(|i| {
                        i["locked"] == true
                            && i["headline"].is_string()
                            && i["targetUrl"].is_string()
                    })
                    .count();
            }
        }
    }
    count > 0
        && count == flags.find_iter(html).count()
        && count == html.matches(r#"\"locked\":true"#).count()
}

// A free article can ship a dormant paywall component in the React payload.
// Both content flags must agree. Any additional reference remains a veto.
fn free_stream(doc: &Html, html: &str) -> bool {
    let mentions = WALL.find_iter(html).take(6).count();
    // A template may use the same wrapper on both locked and free pages.
    // Require the only lock flag, the article and the wrapper to agree.
    if mentions == 5
        && html.matches("isLocked").count() == 1
        && html.matches("isAccessibleForFree").count() == 2
    {
        let mut unlocked = false;
        let mut free = false;
        let mut wrapper = false;
        let mut settings = false;
        for e in doc
            .root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
        {
            if id_or_class(e).any(|s| s.to_ascii_lowercase().contains("locked")) {
                return false;
            }
            wrapper |= named(e, "paywall");
            if e.value().name() != "script" || e.attr("src").is_some() || e.attr("type").is_some() {
                continue;
            }
            let Some(code) = e
                .text()
                .next()
                .filter(|s| s.starts_with("self.__next_f.push([1,"))
            else {
                continue;
            };
            unlocked |= code.contains(r#"\"isLocked\":false,"#);
            settings |= code.contains(r#"\"disable-paywall\":"#)
                && code.contains(r#"\"is-trial-focus-paywall-enabled\":"#);
            if code.contains("isAccessibleForFree") {
                let data = code.replace(r#"\\\""#, r#"\""#);
                free |= data
                    .contains(r#"\"cssSelector\":\".paywall\",\"isAccessibleForFree\":true}"#)
                    && data.contains(r#"\"isAccessibleForFree\":true,\"mainEntityOfPage\":"#);
            }
        }
        return unlocked
            && free
            && wrapper
            && settings
            && html.contains(r#"\"className\":\"paywall"#);
    }
    if mentions == 1 {
        // Some free pages include translations for subscription offers.
        let levels = html.matches("accessLevel").count();
        return levels > 0
            && levels == html.matches(r#"\"accessLevel\":\"free\""#).count()
            && doc
                .root_element()
                .descendants()
                .filter_map(ElementRef::wrap)
                .any(|e| {
                    e.value().name() == "script"
                        && e.text().any(|code| {
                            code.starts_with("self.__next_f.push([1,")
                                && code.contains(r#"\"paywall\":{\"eyebrow\":{\"offers\":"#)
                        })
                });
    }
    if mentions != 3 {
        return false;
    }
    let mut flags = false;
    let mut component = false;
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
    {
        if id_or_class(e).any(|s| s.to_ascii_lowercase().contains("locked")) {
            return false;
        }
        if e.value().name() != "script" || e.attr("src").is_some() || e.attr("type").is_some() {
            continue;
        }
        let Some(code) = e
            .text()
            .next()
            .filter(|s| s.starts_with("self.__next_f.push([1,"))
        else {
            continue;
        };
        flags |= code
            .split_once(r#"\"content_has_paywall\":false"#)
            .is_some_and(|(_, rest)| rest.starts_with([',', '}']))
            && code.contains(r#"\"hasPaywall\":false,"#);
        component |= code.contains(r#"\"paywall\":[[\"$\","#);
    }
    flags && component
}
// The word "premium" may occur in editorial copy or navigation. Keep
// access flags and actual premium containers excluded.
static ACCESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
            r#"(?is)subscriber.only|isAccessibleForFree.{1,10}\s*false|(?:is)?premium.{1,8}\s*true|\b(?:is)?premium[\\'"]*\s*[:=]\s*[\\'"]*(?:registration|paid|locked|subscribers?|members?)\b"#,
        )
        .unwrap()
});
static NUMERIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b(?:isAccessibleForFree[\\'"]*\s*[:=]\s*[\\'"]*0|(?:is)?premium[\\'"]*\s*[:=]\s*[\\'"]*1)\b"#).unwrap()
});
enum StreamAccess {
    Open,
    AdLabel,
    Restricted,
}

fn stream_access(doc: &Html, html: &str, url: &str) -> StreamAccess {
    if !RESTRICTED.is_match(html) {
        return StreamAccess::Open;
    }
    if (WALL.is_match(html) && !free_stream(doc, html))
        || ACCESS.is_match(
            &html
                .replace(r#"svg\",\"premium\":true,\"uiColor"#, "")
                .replace(r#"png\",\"premium\":true,\"uiColor"#, ""),
        )
    {
        return StreamAccess::Restricted;
    }
    let mut access = StreamAccess::Open;
    // A badge or link may use a subscription color on every page. Only
    // discount color utilities when the publisher identifies this exact
    // story as free. Other tokens and access attributes still veto it.
    let free_story = std::cell::LazyCell::new(|| {
        let mut headings = doc
            .root_element()
            .descendent_elements()
            .filter(|n| n.value().name() == "h1");
        let Some(heading) = headings.next() else {
            return false;
        };
        let title = normalize(&heading.text().collect::<String>());
        !url.is_empty()
            && !title.is_empty()
            && headings.next().is_none()
            && super::article_declaration(heading, |item| {
                item["isAccessibleForFree"] == true
                    && item["url"] == url
                    && item["headline"] == title
                    && !embedded::unpublished_or_restricted(item)
                    && item.get("hasPart").is_none()
            }) == Some(true)
    });
    for e in doc.root_element().descendent_elements().filter(|e| {
        premium_flag(*e, |class| {
            matches!(e.value().name(), "a" | "p" | "span")
                && matches!(
                    class,
                    "bg-premium" | "bg-premium-soft" | "text-premium" | "border-premium"
                )
                && *free_story
        })
    }) {
        if e.value().name() != "div"
            || !e
                .value()
                .classes()
                .any(|s| matches!(s, "ad" | "ad-slot" | "ad-container"))
            || premium_flag(e, |class| class == "no-premium")
            || e.descendent_elements()
                .any(|n| matches!(n.value().name(), "p" | "article" | "template"))
        {
            return StreamAccess::Restricted;
        }
        access = StreamAccess::AdLabel;
    }
    access
}

// This fallback has no article declaration. An inner article, widget or
// independently identified panel cannot borrow the page's headline.
fn separate_panel(n: ElementRef, url: &str) -> bool {
    matches!(n.value().name(), "article" | "figure" | "figcaption")
        || owner_layout::uncertain_source(n, url)
        || owner_layout::comment_markup(n)
        || n.value().attrs().any(|(key, value)| match key {
            "data-story-url" | "data-article-url" => value != url,
            "slot" => value != "page-content",
            "role" => !matches!(
                value,
                "main" | "presentation" | "none" | "generic" | "paragraph"
            ),
            "popover" | "itemscope" => true,
            "style" => value.to_ascii_lowercase().contains("collapse"),
            _ => false,
        })
}

// Require the entire extraction to be one visible column. An ad inventory
// exception cannot introduce a heading. A generic page may have its own
// verified headline above the column in the same completed boundary.
fn verified_column(
    root: ElementRef,
    segments: &HashSet<&str>,
    url: &str,
    story: &str,
    heading: Option<NodeId>,
) -> bool {
    let mut parent = None;
    let mut lines = Vec::new();
    let mut after_heading = false;
    use super::owner_layout::linked_heading;
    for e in root.descendent_elements() {
        let tag = e.value().name();
        // A new header or a freestanding link may introduce another story.
        // Links inside the report's paragraphs are ordinary editorial text.
        if after_heading
            && (tag == "header"
                || e.attr("role") == Some("heading")
                || tag == "a"
                    && e.attr("href").is_some()
                    && !e
                        .ancestors()
                        .filter_map(ElementRef::wrap)
                        .any(|a| a.value().name() == "p"))
        {
            return false;
        }
        if !(matches!(tag, "p" | "h1" | "strong" | "b") || super::heading_tag(tag))
            || containing_segment(e, segments).is_none()
        {
            continue;
        }
        if linked_heading(e) {
            return false;
        }
        if matches!(tag, "strong" | "b") {
            continue;
        }
        let id = e.parent().map(|p| p.id());
        let mut owner = false;
        let is_heading = Some(e.id()) == heading;
        if (tag == "h1" && !is_heading)
            || (heading.is_some() && !is_heading && (tag != "p" || !after_heading))
            || parent.is_some() && parent != id
            || e.ancestors()
                .chain(e.descendants())
                .filter_map(ElementRef::wrap)
                .any(|n| {
                    if n.attr("id").is_some_and(|id| segments.contains(id)) {
                        // Only the completed server slot may still be hidden.
                        n.value()
                            .attrs()
                            .any(|(k, _)| !matches!(k, "id" | "hidden"))
                            || n.prev_siblings()
                                .find_map(ElementRef::wrap)
                                .is_some_and(linked_heading)
                    } else if heading.is_some() {
                        separate_panel(n, url)
                    } else {
                        n.value().name() == "article" && std::mem::replace(&mut owner, true)
                            || owner_layout::article_conflict(n, url)
                    }
                })
        {
            return false;
        }
        if is_heading {
            after_heading = true;
        } else {
            parent = id;
            lines.push(e.text().collect::<String>());
        }
    }
    !lines.is_empty() && normalize(&lines.join(" ")) == normalize(story)
}

fn premium_attribute(e: ElementRef) -> bool {
    premium_flag(e, |_| false)
}

fn premium_flag(e: ElementRef, decoration: impl Fn(&str) -> bool) -> bool {
    e.value().attrs().any(|(k, v)| {
        if k == "class" {
            // An ad slot's inventory label says nothing about access to
            // the surrounding article. Still check every other token.
            let link = e.value().name() == "a" && e.attr("href").is_some();
            return v.split_ascii_whitespace().any(|class| {
                class.to_ascii_lowercase().contains("premium")
                    && !(link && matches!(class, "bg-premium" | "hover:bg-premium-30"))
                    && !decoration(class)
            });
        }
        k.to_ascii_lowercase().contains("premium")
            || (matches!(k, "id" | "name" | "property" | "data-access" | "data-level")
                && v.to_ascii_lowercase().contains("premium"))
            || (k == "content" && v.eq_ignore_ascii_case("premium"))
    })
}

// A completed insertion can continue an existing article column instead of
// starting a separate one. Require one matching body and its original slot.
pub(super) fn continuation<'a>(
    winner: ElementRef<'a>,
    segments: &HashSet<&str>,
) -> Option<ElementRef<'a>> {
    if segments.is_empty() {
        return None;
    }
    let parent = winner.parent().and_then(ElementRef::wrap)?;
    let (lead, slot, tail) = if parent.attr("id").is_some_and(|id| segments.contains(id)) {
        (
            parent.prev_siblings().find_map(ElementRef::wrap)?,
            parent,
            winner,
        )
    } else {
        let slot = super::next_element(winner)?;
        (winner, slot, slot.child_elements().next()?)
    };
    if slot.value().name() != "div"
        || !segments.contains(slot.attr("id")?)
        || slot.child_elements().nth(1).is_some()
    {
        return None;
    }
    let marker = super::next_element(slot)?;
    if marker.value().name() != "template"
        || !marker.attr("id")?.starts_with("P:")
        || super::restricted_region(marker)
        || super::noneditorial_attributes(marker)
    {
        return None;
    }
    let mut bases = tail
        .value()
        .classes()
        .filter_map(|c| c.strip_suffix("-continuation"))
        .filter(|s| s.ends_with("article-body"));
    let base = bases.next()?;
    if bases.next().is_some() || !named(lead, base) || !named(tail, base) {
        return None;
    }
    Some(if lead == winner { tail } else { lead })
}

pub(super) fn streamed_body(e: ElementRef, segments: &HashSet<&str>) -> bool {
    // Score a story made entirely of completed sibling boundaries as one body.
    // Otherwise a long opening can outscore every later section on its own.
    if e.value().name() == "article" {
        // Direct prose panels and further nested panels share one
        // editorial owner. Let the normal walker suppress ads and hidden
        // descendants rather than picking the longest nested grid.
        if e.child_elements()
            .filter(|c| named(*c, "payload-richtext") && !named(*c, "cms-html"))
            .nth(1)
            .is_some()
            && containing_segment(e, segments).is_some()
        {
            return true;
        }
        let mut completed = 0;
        for child in e.child_elements() {
            match child.value().name() {
                "div" if child.attr("id").is_some_and(|id| segments.contains(id)) => completed += 1,
                "template" | "script" | "h1" => {}
                _ => return false,
            }
        }
        return completed > 1;
    }
    known_wrapper(e)
}

fn known_wrapper(e: ElementRef) -> bool {
    named(e, "o-article__content-wrapper")
        || (e.value().classes().any(|c| c.starts_with("body_body__"))
            && e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| named(p, "data-zoomable")))
}

fn website_story(
    doc: &Html,
    segments: &HashSet<&str>,
    url: &str,
    selected: &str,
    story: &str,
) -> bool {
    let mut headings = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|h| h.value().name() == "h1");
    let verified = headings
        .next()
        .filter(|_| headings.next().is_none())
        .and_then(|h| {
            if !std::iter::once(h)
                .chain(h.ancestors().filter_map(ElementRef::wrap))
                .all(|a| !hidden(a, false, segments, false, false))
            {
                return None;
            }
            let segment = containing_segment(h, segments)?;
            let title = normalize(&h.text().collect::<String>());
            if title.is_empty() {
                return None;
            }
            // An explicit access declaration always takes precedence.
            if let Some(free) = article_access(h, Some(&title)) {
                return free.then_some(segment);
            }
            // Some publishers stream an entire article under generic site
            // metadata. Verify where the server placed it before accepting it.
            let root = doc.root_element();
            let address = embedded::unique_meta(root, url, "og:url")?;
            let same_path = !url.contains(['?', '#'])
                && (address.strip_suffix('/') == Some(url)
                    || url.strip_suffix('/') == Some(address));
            if url.is_empty()
                || selected != title
                || (address != url && !same_path)
                || embedded::conflicting_url(root, address)
                || embedded::unique_meta(root, url, "og:title")? != title
                || embedded::disputed_publication(root, url)
            {
                return None;
            }
            let panel = ElementRef::wrap(doc.tree.get(segment)?)?;
            let in_main = panel.ancestors().filter_map(ElementRef::wrap).any(|n| {
                n.value().name() == "main"
                    || n.attr("role") == Some("main")
                    || n.attr("slot") == Some("page-content")
            });
            (in_main && verified_column(panel, segments, url, story, Some(h.id())))
                .then_some(segment)
        });
    doc.root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .any(|e| {
            (known_wrapper(e) || named(e, "c-article-container") || verified == Some(e.id()))
                && e.descendants()
                    .filter_map(ElementRef::wrap)
                    .filter(|v| {
                        matches!(v.value().name(), "p" | "li")
                            && v.text().flat_map(str::chars).nth(54).is_some()
                            && containing_segment(*v, segments).is_some()
                            && std::iter::once(*v)
                                .chain(v.ancestors().filter_map(ElementRef::wrap))
                                .all(|a| !hidden(a, false, segments, false, false))
                    })
                    .take(2)
                    .map(|v| v.text().flat_map(str::chars).take(300).count())
                    .sum::<usize>()
                    >= 110
        })
}

// React streams finished Suspense boundaries in hidden divs. Only accept a
// concrete completion instruction for a pending template, without running JS.
pub(super) fn completed_segments<'a>(
    doc: &'a Html,
    slots: &mut HashMap<&'a str, NodeId>,
) -> HashSet<&'a str> {
    static COMPLETE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?:^|;)\$RC\("(B:[0-9a-f]+)","(S:[0-9a-f]+)"\);?$"#).unwrap()
    });
    // React can defer a completion until styles load. Accept only literal
    // stylesheet lists in the known call shape. Never fetch or execute them.
    static STYLED: LazyLock<Regex> = LazyLock::new(|| {
        let chunk = r#"\["(?:https://[a-zA-Z0-9.-]+(?:/[a-zA-Z0-9._-]+)*)?/_next/static/chunks/[a-zA-Z0-9._-]+\.css(?:\?dpl=[a-zA-Z0-9_-]+)?","next"\]"#;
        let dynamic = r#"\["/_next/static/css/[a-zA-Z0-9_-]+\.css","dynamic","as","style"\]"#;
        let css = format!(r"(?:{chunk}|{dynamic})");
        Regex::new(&format!(
            r#"(?:^|;)\$RR\("(B:[0-9a-f]+)","(S:[0-9a-f]+)",\[(?:{css}(?:,{css})*)?\]\);?$"#
        ))
        .unwrap()
    });
    static INSERT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?:^|;)\$RS\("(S:[0-9a-f]+)","(P:[0-9a-f]+)"\);?$"#).unwrap()
    });
    let mut segments = HashSet::new();

    // Deferred script types only represent executable instructions when
    // the loader on this document declares the same prefix.
    static LOADER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^/cdn-cgi/scripts/[a-f0-9]+/cloudflare-static/rocket-loader\.min\.js$")
            .unwrap()
    });
    let mut deferred = None;
    let mut ids = HashSet::new();
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
    {
        if e.value().name() == "script"
            && e.attr("src").is_some_and(|src| LOADER.is_match(src))
            && e.attr("type").is_none()
            && e.attr("defer").is_some()
        {
            if let Some((key, _)) = e.attr("data-cf-settings").and_then(|v| v.split_once("-|")) {
                if key.len() == 24 && key.bytes().all(|c| c.is_ascii_hexdigit()) {
                    deferred = Some(format!("{key}-text/javascript"));
                }
            }
        }
        if id_or_class(e).any(|s| {
            s.split_ascii_whitespace().any(|v| {
                let v = v.to_ascii_lowercase();
                v == "locked"
                    || v.starts_with("locked_")
                    || v.starts_with("locked-")
                    || v == "is-locked"
            })
        }) {
            return HashSet::new();
        }
        if let Some(id) = e
            .attr("id")
            .filter(|id| id.starts_with("S:") || id.starts_with("P:") || id.starts_with("B:"))
        {
            if !ids.insert(id) {
                return HashSet::new();
            }
        }
    }
    // A completed segment can itself contain a pending boundary. Its template
    // precedes the script revealing the parent, so revisit until stable, bounding work on malformed chains.
    for _ in 0..6 {
        let previous = segments.len();
        let mut pending = HashMap::new();
        let mut seen = HashSet::new();
        let mut skip = None;
        for edge in doc.root_element().traverse() {
            let n = match edge {
                Edge::Close(n) if skip == Some(n.id()) => {
                    skip = None;
                    continue;
                }
                Edge::Open(n) if skip.is_none() => n,
                _ => continue,
            };
            let Some(e) = ElementRef::wrap(n) else {
                continue;
            };
            match e.value().name() {
                "meta"
                    if e.attr("property") == Some("og:type")
                        && e.attr("content") != Some("article") =>
                {
                    if !matches!(e.attr("content"), Some("website" | "video.other")) {
                        return HashSet::new();
                    }
                }
                "div" if e.attr("hidden").is_some() => {
                    if let Some(id) = e.attr("id") {
                        seen.insert(id);
                    }
                }
                "template"
                    if e.prev_sibling()
                        .is_some_and(|n| n.value().as_comment().is_some_and(|c| &**c == "$?")) =>
                {
                    if let Some(id) = e.attr("id").filter(|v| v.starts_with("B:")) {
                        pending.insert(id, e.id());
                    }
                }
                // A child placeholder is usable only in a completed, reachable segment.
                "template" => {
                    if let Some(id) = e.attr("id").filter(|v| v.starts_with("P:")) {
                        if e.ancestors().filter_map(ElementRef::wrap).any(|a| {
                            a.attr("hidden").is_some()
                                && a.attr("id").is_some_and(|v| segments.contains(v))
                        }) {
                            pending.insert(id, e.id());
                        }
                    }
                }
                "script"
                    if (e.attr("type").is_none() || e.attr("type") == deferred.as_deref())
                        && e.attr("src").is_none() =>
                {
                    let code = e.text().next().unwrap_or_default().trim();
                    let instruction = if code.starts_with("$RC(")
                        || code.starts_with("$RB=[];")
                        || code.starts_with("$RC=function(b,")
                    {
                        COMPLETE.captures(code).map(|c| c.extract::<2>().1)
                    } else if code.starts_with("$RR(") || code.starts_with("$RX=function(b,") {
                        STYLED.captures(code).map(|c| c.extract::<2>().1)
                    } else if code.starts_with("$RS(") || code.starts_with("$RS=function(") {
                        INSERT.captures(code).map(|c| {
                            let (_, [segment, placeholder]) = c.extract();
                            [placeholder, segment]
                        })
                    } else {
                        None
                    };
                    if let Some([boundary, segment]) = instruction {
                        if let Some(dest) = pending.remove(boundary) {
                            // Both $RC and $RS payloads can arrive out of reading order.
                            if seen.contains(segment) && segments.insert(segment) {
                                slots.insert(segment, dest);
                            }
                        }
                    }
                }
                _ => {}
            }
            if hidden(e, false, &segments, false, false) {
                skip = Some(n.id());
            }
        }
        if previous == segments.len() {
            break;
        }
    }

    segments
}

// A photo and its credit can be the only paragraphs outside the stream.
pub(super) fn caption_only(doc: &Html, body: &str) -> bool {
    let Some((caption, credit)) = body.split_once("\n\n") else {
        return false;
    };
    let root = doc.root_element();
    if credit.contains('\n') || super::open_graph(root, "og:image:alt") != Some(caption) {
        return false;
    }
    root.descendent_elements().any(|e| {
        e.value().name() == "div" && super::named(e, "text-info") && {
            let mut lines = e.child_elements();
            matches!((lines.next(), lines.next(), lines.next()), (Some(a), Some(b), None)
                if a.value().name() == "p" && b.value().name() == "p"
                && super::named(b, "font-bold")
                && a.text().eq([caption]) && b.text().eq([credit]))
        }
    })
}

// The public deck can arrive in a completed boundary above a paid story.
// Return only the independently published description after verifying
// the same text directly under the article heading in that boundary.
pub(super) fn published_deck(doc: &Html, title: &str) -> Option<String> {
    if title.is_empty() {
        return None;
    }
    let elements = || {
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
    };
    let mut deck = None;
    let mut published_subtitle = false;
    for e in elements().filter(|e| {
        super::embedded::active_script(*e) && e.attr("type") == Some("application/ld+json")
    }) {
        let Some(raw) = e
            .text()
            .next()
            .filter(|v| v.len() <= 256 * 1024 && v.contains("NewsArticle"))
        else {
            continue;
        };
        let item: serde_json::Value = serde_json::from_str(raw).ok()?;
        if item["@type"] == "NewsArticle"
            && item["headline"]
                .as_str()
                .is_some_and(|s| normalize(s) == title)
            && item["isAccessibleForFree"] == false
        {
            if deck.is_some() {
                return None;
            }
            deck = Some(normalize(item["description"].as_str()?));
            published_subtitle = item["speakable"]["cssSelector"]
                == serde_json::json!(["#article-title", "#article-subtitle"]);
        }
    }
    let deck = deck.filter(|s| s.chars().nth(59).is_some() && s.len() <= 4096)?;
    let mut slots = HashMap::new();
    let segments = completed_segments(doc, &mut slots);
    // A boundary can originate outside a restricted container and be
    // inserted inside one. Validate both ends before accepting a deck.
    for dest in slots.values() {
        if doc
            .tree
            .get(*dest)?
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|a| super::access_marker(a) || id_or_class(a).any(|s| RESTRICTED.is_match(s)))
        {
            return None;
        }
    }
    let blocked = |a| {
        hidden(a, true, &segments, false, false)
            || super::noneditorial_detail(a)
            || super::sponsored_element(a)
            || super::access_marker(a)
            || id_or_class(a).any(|s| RESTRICTED.is_match(s))
    };
    for h in elements().filter(|e| e.value().name() == "h1") {
        let Some(d) = super::next_element(h) else {
            continue;
        };
        if !matches!(d.value().name(), "div" | "p") || d.child_elements().next().is_some() {
            continue;
        }
        let mut article = false;
        let mut complete = false;
        if std::iter::once(h)
            .chain([d])
            .chain(h.ancestors().filter_map(ElementRef::wrap))
            .any(|a| {
                article |= a.value().name() == "article";
                complete |= a.attr("id").is_some_and(|id| segments.contains(id));
                blocked(a)
            })
        {
            continue;
        }
        if article
            && complete
            && super::visible_heading(h, &segments) == title
            && super::visible_heading(d, &segments) == deck
        {
            return Some(deck);
        }
    }
    // Some publishers identify the public title and subtitle separately.
    // Require the subtitle before the paywall, in a slot under the same main.
    if !published_subtitle {
        return None;
    }
    let unique = |id| {
        let mut nodes = elements().filter(|e| e.attr("id") == Some(id));
        nodes.next().filter(|_| nodes.next().is_none())
    };
    let h = unique("article-title")?;
    let d = unique("article-subtitle")?;
    let body = unique("ob-article-body")?;
    if h.value().name() != "h1"
        || d.value().name() != "span"
        || d.child_elements().next().is_some()
        || body.child_elements().next() != Some(d)
        || !super::named(super::next_element(d)?, "paywall")
        || super::visible_heading(h, &segments) != title
        || super::visible_heading(d, &segments) != deck
    {
        return None;
    }
    let segment = body
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.attr("hidden").is_some())?;
    let main = doc
        .tree
        .get(*slots.get(segment.attr("id")?)?)?
        .parent()
        .and_then(ElementRef::wrap)?;
    if main.value().name() != "main" || !h.ancestors().any(|a| a.id() == main.id()) {
        return None;
    }
    for e in [h, d] {
        if std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .any(|a| blocked(a) || premium_attribute(a))
        {
            return None;
        }
    }
    Some(deck)
}
