//! Read the primary story and only the feed it explicitly embeds.
use super::{
    embedded::{active_script, conflicting_url_with_alias, disputed_state},
    normalize, open_graph, owner_layout,
};
use scraper::{ElementRef, Html};
use serde_json::Value;

fn rejected(v: &Value) -> bool {
    [v, &v["additional_properties"], &v["additionalProperties"]]
        .iter()
        .any(|data| {
            disputed_state(data)
                || data.get("content_restrictions").is_some()
                || data.get("contentRestrictions").is_some()
                || data.get("contentCode").is_some_and(|c| c != "free")
                || data.get("is_published").is_some_and(|flag| flag != true)
                || data.get("hidden").is_some_and(|flag| flag != false)
        })
}

pub(super) fn recover(
    doc: &Html,
    request: &str,
    current: &super::Article,
    allow_failed_layout: bool,
) -> Option<(String, Option<String>)> {
    let root = doc.root_element();
    let elements = || root.descendants().filter_map(ElementRef::wrap);
    if open_graph(root, "og:type")? != "article" {
        return None;
    }
    let url = open_graph(root, "og:url")?;
    let parsed = url::Url::parse(url).ok()?;
    let mut canonical =
        elements().filter(|e| e.value().name() == "link" && e.attr("rel") == Some("canonical"));
    let original = canonical.next()?.attr("href")?;
    if parsed.scheme() != "https"
        || canonical.next().is_some()
        || conflicting_url_with_alias(root, url, |href| href == original)
    {
        return None;
    }
    let mut scripts = elements().filter(|e| {
        active_script(*e)
            && e.attr("id") == Some("fusion-metadata")
            && e.attr("type") == Some("application/javascript")
    });
    let source = scripts.next()?;
    let script = source.text().next()?;
    if scripts.next().is_some()
        || script.len() > 1024 * 1024
        || !script.starts_with("window.Fusion=")
        || script.matches("Fusion.globalContent=").count() != 1
    {
        return None;
    }
    let literal = script.split_once(";Fusion.globalContent=")?.1;
    let same_url = request.trim_end_matches('/') == url.trim_end_matches('/');
    if !same_url && !script.contains("live-blog-posts") {
        return None;
    }
    let mut stream = serde_json::Deserializer::from_str(literal).into_iter::<Value>();
    let story = stream.next()?.ok()?;
    let path = parsed.path();
    let id = story["_id"].as_str()?;
    let tail = literal[stream.byte_offset()..].trim_start();
    if !tail.starts_with(';')
        || rejected(&story)
        || story["type"] != "story"
        || id.len() < 10
        || path.trim_end_matches('/').rsplit('/').next() != Some(id)
    {
        return None;
    }
    // A syndicated edition can credit the original source as canonical.
    // Require an explicit cross-reference from the public edition itself.
    // Never use an alias for a feed, a failed layout or a different URL.
    if original != url {
        let origin = url::Url::parse(original).ok()?;
        if !same_url
            || story["syndicatedCanonicalUrl"] != original
            || story["id"] != id
            || origin.scheme() != "https"
            || !origin.username().is_empty()
            || origin.password().is_some()
            || origin.query().is_some()
            || origin.fragment().is_some()
            || origin.path().trim_matches('/').is_empty()
            || origin.host() == parsed.host()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || tail.contains("live-blog-posts")
        {
            return None;
        }
        return public_continuation(source, &story, &parsed, current, true)
            .map(|body| (body, None));
    }
    if tail.contains("live-blog-posts")
        && story["elements"].as_array().is_some_and(|blocks| {
            blocks.iter().all(|b| {
                matches!(
                    b["type"].as_str(),
                    Some("raw_html" | "image" | "video" | "custom_embed")
                )
            })
        })
    {
        active_assignment(script)?;
        return live_coverage(source, &story, &parsed, request, current, tail);
    }
    if !same_url {
        return None;
    }
    if story.get("elements").is_some() {
        return public_continuation(source, &story, &parsed, current, false)
            .map(|body| (body, None));
    }
    if !allow_failed_layout
        || !current.text.is_empty()
        || !elements().any(|e| {
            e.attr("data-fusion-message") == Some("Could not render component [layouts:article]")
        })
        || story["subtype"] != "default"
        || story["canonical_url"] != path
        || story["website_url"] != path
        || story["headlines"]["basic"] != open_graph(root, "og:title")?
    {
        return None;
    }
    super::date::resolve("", &[story["first_publish_date"].as_str()?.to_owned()])?;
    let mut paragraphs = Vec::new();
    let mut count = 0;
    for item in story["content_elements"].as_array()? {
        if rejected(item) {
            return None;
        }
        match item["type"].as_str()? {
            "text" | "header" => {}
            "image" | "video" => continue,
            _ => return None,
        }
        // Allow only literal emphasis delimiters, never attributes or other markup.
        let text = normalize(
            &item["content"]
                .as_str()?
                .replace("<b>", "")
                .replace("</b>", ""),
        );
        if text.is_empty() {
            continue;
        }
        if item["type"] == "text" {
            count += 1;
        }
        if text.contains('<') || text.to_ascii_lowercase().starts_with("advertisement") {
            return None;
        }
        paragraphs.push(text);
    }
    (count >= 2
        || (count == 1 && paragraphs.len() == 1 && paragraphs[0].chars().nth(199).is_some()))
    .then(|| (paragraphs.join("\n\n"), None))
}

// Both the publisher and the structured article must identify this story
// as public. A subscription widget elsewhere on the page is not decisive.
fn public_story(
    source: ElementRef,
    story: &Value,
    canonical: &url::Url,
    edition: &url::Url,
    current: &super::Article,
    published: Option<&str>,
) -> Option<()> {
    let headline = story["headline"].as_str()?;
    let root = source.ancestors().filter_map(ElementRef::wrap).last()?;
    if story["contentCode"] != "free"
        || story["isPublished"] != true
        || story["canonicalUrl"] != canonical.path()
        || story["websiteUrl"] != edition.path()
        || story.get("id").is_some_and(|id| *id != story["_id"])
        || story["headlines"]
            .get("basic")
            .is_some_and(|title| title != headline)
        || current.title.is_empty()
        || normalize(headline) != current.title
        || root.descendent_elements().any(|e| {
            e.value().name() == "article"
                && super::restricted_region(e)
                && e.descendent_elements().any(|h| {
                    h.value().name() == "h1"
                        && normalize(&h.text().collect::<String>()) == current.title
                })
        })
        || super::article_declaration(source, |item| {
            !rejected(item)
                && item["headline"] == headline
                && item.get("url").is_none_or(|v| v == edition.as_str())
                && item["mainEntityOfPage"]["@id"] == edition.as_str()
                && published.is_none_or(|stamp| item["datePublished"] == stamp)
        }) != Some(true)
    {
        return None;
    }
    Some(())
}

fn same_route(config: &Value, path: &str) -> bool {
    ["uri", "website_url"]
        .iter()
        .all(|k| config["query"].get(*k).is_none_or(|s| s == path))
}

// Only literal site settings may precede a public content assignment.
fn active_assignment(script: &str) -> Option<()> {
    let prefix = script
        .strip_prefix("window.Fusion=window.Fusion||{};")?
        .split_once("Fusion.globalContent=")?
        .0;
    for assignment in prefix.split_terminator(';') {
        let (key, value) = assignment
            .trim_start()
            .strip_prefix("Fusion.")?
            .split_once('=')?;
        if !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        serde_json::from_str::<String>(value).ok()?;
    }
    Some(())
}

fn public_continuation(
    source: ElementRef,
    story: &Value,
    url: &url::Url,
    current: &super::Article,
    syndicated: bool,
) -> Option<String> {
    if current.text.is_empty() {
        return None;
    }
    public_story(source, story, url, url, current, None)?;
    let root = source.ancestors().filter_map(ElementRef::wrap).last()?;
    let mut lines = Vec::new();
    for block in story["elements"].as_array()? {
        if !matches!(block["type"].as_str(), Some("text" | "header")) {
            continue;
        }
        if rejected(block) {
            return None;
        }
        let raw = block["content"].as_str()?;
        let line = if raw.contains(['<', '&']) {
            let fragment = Html::parse_fragment(raw);
            // Skip the synthetic html root of the fragment.
            if fragment
                .root_element()
                .descendent_elements()
                .skip(1)
                .any(|e| {
                    !matches!(e.value().name(), "a" | "b" | "i" | "strong" | "em" | "span")
                        || e.value()
                            .attrs()
                            .any(|(a, _)| !matches!(a, "href" | "target" | "rel" | "title"))
                })
            {
                return None;
            }
            normalize(&fragment.root_element().text().collect::<String>())
        } else {
            normalize(raw)
        };
        if !line.is_empty() {
            lines.push(line);
        }
    }
    let body = lines.join("\n\n");
    // Preserve numbers, signs and negation. A subsequence of matching
    // words could turn a fall into a rise or silently change an amount.
    let mut selected = current.text.as_str();
    if let Some((first, rest)) = selected.split_once("\n\n") {
        if root.descendent_elements().any(|e| {
            e.value().name() == "figcaption" && normalize(&e.text().collect::<String>()) == first
        }) {
            selected = rest;
        }
    }
    if let Some(extra) = credited_tail(source, story, selected, &body) {
        confirm_preview(source, story, url.as_str(), current, selected, &lines)?;
        return Some(format!("{}{extra}", current.text));
    }
    if syndicated {
        // Do not repair conflicting words, captions or clipped links across editions.
        body.strip_prefix(selected)
            .filter(|s| s.starts_with(char::is_whitespace))?;
        confirm_preview(source, story, url.as_str(), current, selected, &lines)?;
        return Some(body);
    }
    if body.len() <= current.text.len() {
        return None;
    }
    // A heavily linked first paragraph can score as navigation. Only
    // restore it when its words are also visible in the article.
    let mut preview = body.as_str();
    if let Some((first, rest)) = body.split_once("\n\n") {
        if rest.starts_with(selected)
            && root.descendent_elements().any(|p| {
                p.value().name() == "p"
                    && p.child_elements().any(|a| a.value().name() == "a")
                    && normalize(&p.text().collect::<String>()) == first
                    && p.ancestors()
                        .filter_map(ElementRef::wrap)
                        .any(|e| e.value().name() == "article")
                    && !p
                        .descendent_elements()
                        .chain(p.ancestors().filter_map(ElementRef::wrap))
                        .any(|e| {
                            super::unrelated_detail(e)
                                || super::embedded::conflicting_labels(e, url.as_str())
                        })
            })
        {
            preview = rest;
        }
    }
    if preview
        .strip_prefix(selected)
        .is_some_and(|tail| tail.starts_with(char::is_whitespace))
    {
        return Some(body);
    }
    // A link split between spans can lose a word at the clipping point.
    // Accept only a complete line also present verbatim in the page.
    let (lead, last) = selected.rsplit_once("\n\n")?;
    let next = body
        .strip_prefix(lead)?
        .strip_prefix("\n\n")?
        .lines()
        .next()?;
    root.descendent_elements()
        .any(|p| {
            p.value().name() == "p"
                && p.child_elements().any(|e| {
                    if !super::named(e, "ellipsis") {
                        return false;
                    }
                    let prefix = normalize(&e.text().collect::<String>());
                    !prefix.is_empty()
                        && last.strip_prefix(&prefix).is_some_and(|rest| {
                            next.starts_with(&prefix) && next.ends_with(rest.trim_start())
                        })
                })
                && normalize(&p.text().collect::<String>()) == next
        })
        .then_some(body)
}

// A public article may render its byline separately from the story blocks.
// Keep the entire visible selection. Append only whole paragraphs after an
// exact match for the reporting, never a live widget or a rewritten opening.
fn credited_tail<'a>(
    source: ElementRef,
    story: &Value,
    selected: &str,
    body: &'a str,
) -> Option<&'a str> {
    let (credit, report) = selected.strip_prefix("By ")?.split_once("\n\n")?;
    let tail = body
        .strip_prefix(report)
        .filter(|s| s.starts_with("\n\n"))?;
    let (name, place) = credit.split_once(" in ").unwrap_or((credit, ""));
    if name.split_whitespace().nth(1).is_none()
        || place.split_whitespace().any(|word| {
            !word.starts_with(char::is_uppercase) || !word.chars().all(char::is_alphabetic)
        })
        || report
            .split("\n\n")
            .filter(|s| s.chars().nth(49).is_some())
            .nth(1)
            .is_none()
        || super::article_declaration(source, |item| {
            let author = match item["author"].as_array().map(Vec::as_slice) {
                Some([person]) => person,
                _ => &item["author"],
            };
            author["@type"] == "Person" && author["name"] == name && !rejected(author)
        }) != Some(true)
    {
        return None;
    }
    if rejected(&story["credits"])
        || story
            .get("author")
            .is_some_and(|a| rejected(a) || a["name"] != name)
    {
        return None;
    }
    if let Some(by) = story["credits"].get("by") {
        match by.as_array()?.as_slice() {
            [] => {}
            [author] if author["name"] == name && !rejected(author) => {}
            _ => return None,
        }
    }
    Some(tail)
}

// Cross-edition copy and a separately credited opening need one owner.
// Match the actual selection, including its punctuation, to that article.
// An arbitrary caption or hidden word elsewhere cannot complete the proof.
fn confirm_preview(
    source: ElementRef,
    story: &Value,
    url: &str,
    current: &super::Article,
    selected: &str,
    lines: &[String],
) -> Option<()> {
    let script = source.text().next()?;
    active_assignment(script)?;
    // A second assignment (including a later edit of an individual
    // field) makes the first JSON snapshot an unreliable copy.
    let mut assignments = script.split("Fusion.globalContent").skip(1);
    assignments.next()?.strip_prefix('=')?;
    if let Some(rest) = assignments.next() {
        let config = rest
            .strip_prefix("Config")?
            .trim_start()
            .strip_prefix('=')?
            .trim_start();
        if assignments.next().is_some() {
            return None;
        }
        let route = serde_json::Deserializer::from_str(config)
            .into_iter::<Value>()
            .next()?
            .ok()?;
        if rejected(&route) || !same_route(&route, story["websiteUrl"].as_str()?) {
            return None;
        }
    }
    let root = source.ancestors().filter_map(ElementRef::wrap).last()?;
    let restricted = |v: &Value| {
        [v, &v["additional_properties"], &v["additionalProperties"]]
            .into_iter()
            .any(|record| super::embedded::disputed_state_with(record, &["isMembersOnly"]))
    };
    let disputed_script = |node: ElementRef| {
        owner_layout::disputed_slot(node, url)
            || ["data-story-id", "data-article-id", "data-post-id"]
                .iter()
                .any(|k| node.attr(k).is_some_and(|id| story["_id"] != id))
            || node
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|a| owner_layout::disputed_report(a, url))
    };
    if ["website_url", "canonical_url"]
        .iter()
        .any(|key| story.get(*key).is_some_and(|u| *u != story["websiteUrl"]))
        || restricted(story)
        || story["elements"].as_array()?.iter().any(restricted)
        || story.get("content_elements").is_some()
        || disputed_script(source)
        || root.descendent_elements().any(|e| {
            super::embedded::structured_script(e)
                && (disputed_script(e) || e.text().any(|s| s.contains("\"articleBody\"")))
        })
        || super::article_declaration(source, |v| {
            !restricted(v)
                && v.get("canonicalUrl").is_none_or(|u| u == url)
                && v["mainEntityOfPage"].get("url").is_none_or(|u| u == url)
        }) != Some(true)
    {
        return None;
    }
    let mut titles = root
        .descendent_elements()
        .filter(|e| e.value().name() == "h1");
    let title = titles.next()?;
    let owner = title
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "article")?;
    let text = |e: ElementRef| normalize(&e.text().collect::<String>());
    let disputed = |row: ElementRef| {
        std::iter::once(row)
            .chain(row.ancestors().filter_map(ElementRef::wrap))
            .any(|n| {
                owner_layout::disputed_report(n, url)
                    || (n.value().name() == "article" && n != owner)
            })
    };
    if titles.next().is_some()
        || owner_layout::linked_heading(title)
        || disputed(title)
        || super::visible_heading(title, &Default::default()) != current.title
        || owner.descendent_elements().any(|n| {
            // A whole copy can be collapsed by CSS. Explicit access
            // declarations, withdrawal and hidden inline edits take priority.
            if n.attr("hidden").is_some()
                || n.attr("aria-hidden") == Some("true")
                || super::explicit_denial(n)
                || owner_layout::declared_conflict(n)
            {
                return n.text().any(|s| !s.trim().is_empty());
            }
            if !super::noneditorial_attributes(n) {
                return false;
            }
            let withheld = text(n);
            !withheld.is_empty() && lines.iter().any(|line| withheld.contains(line))
        })
    {
        return None;
    }
    if current.text != selected {
        let caption = current.text.split_once("\n\n")?.0;
        if caption.split_once(':').is_some_and(|(label, _)| {
            label.eq_ignore_ascii_case("correction") || label.eq_ignore_ascii_case("retraction")
        }) || !owner
            .descendent_elements()
            .any(|n| n.value().name() == "figcaption" && text(n) == caption && !disputed(n))
        {
            return None;
        }
    }
    let mut rows = owner
        .descendent_elements()
        .filter(|e| e.value().name() == "p")
        .peekable();
    if rows.peek().is_some_and(|e| {
        e.value().classes().any(|c| super::CAPTION.is_match(c)) && !selected.starts_with(&text(*e))
    }) {
        rows.next();
    }
    for line in selected.split("\n\n") {
        let row = rows.next()?;
        if disputed(row) {
            return None;
        }
        if text(row) == line
            && (selected != line || lines.first()? == line)
            && !row
                .descendent_elements()
                .skip(1)
                .any(|e| owner_layout::disputed_report(e, url))
        {
            continue;
        }
        // A visible, clipped first line is credible only if the complete
        // paragraph is also present, character for character, at its source.
        let first = row.child_elements().next()?;
        if selected != line
            || !super::named(first, "ellipsis")
            || text(first) != line
            || owner_layout::disputed_report(first, url)
            || text(row) != *lines.first()?
        {
            return None;
        }
    }
    // Some public pages carry the remaining report twice. An unmatched
    // correction or withheld paragraph must never be silently overwritten.
    if rows.peek().is_none() {
        return Some(());
    }
    if selected != current.text || selected.contains('\n') {
        return None;
    }
    for expected in lines.iter().skip(1) {
        let row = rows.next()?;
        if text(row) != *expected
            || row.descendent_elements().skip(1).any(|e| {
                owner_layout::disputed_report(e, url) || super::story_focus::ambiguous_inline(e)
            })
            || std::iter::once(row)
                .chain(row.ancestors().filter_map(ElementRef::wrap))
                .take_while(|e| *e != owner)
                .any(|e| {
                    super::story_focus::ambiguous_inline(e)
                        || owner_layout::comment_markup(e)
                        || ["data-story-url", "data-article-url", "data-post-url"]
                            .iter()
                            .any(|k| e.attr(k).is_some_and(|v| v != url))
                })
        {
            return None;
        }
    }
    rows.next().is_none().then_some(())
}

// A regional edition can use another path for the same story. Require the
// request, publication date and public record to agree before using its feed.
fn live_coverage(
    source: ElementRef,
    story: &Value,
    canonical: &url::Url,
    request: &str,
    current: &super::Article,
    tail: &str,
) -> Option<(String, Option<String>)> {
    let path = story["websiteUrl"].as_str()?;
    let mut edition = canonical.clone();
    edition.set_path(path);
    let id = story["_id"].as_str()?;
    let stamp = story["displayDate"].as_str()?;
    if canonical.query().is_some()
        || canonical.fragment().is_some()
        || story["id"] != id
        || path.trim_end_matches('/').rsplit('/').next() != Some(id)
        || (request != edition.as_str() && edition.as_str().strip_suffix('/') != Some(request))
        || chrono::DateTime::parse_from_rfc3339(stamp).is_err()
        || current.publish_date.as_ref().is_some_and(|date| {
            super::date::resolve("", &[stamp.to_owned()]).as_ref() != Some(date)
        })
    {
        return None;
    }
    public_story(source, story, canonical, &edition, current, Some(stamp))?;
    let mut embeds = story["elements"]
        .as_array()?
        .iter()
        .filter(|b| b["type"] == "custom_embed");
    let block = embeds.next()?;
    let embed = &block["embed"];
    let config = &embed["config"];
    let channel = config["channelId"].as_str()?;
    let tenant = config["tenantKey"].as_str()?;
    let filter = &config["filter"];
    if embeds.next().is_some()
        || [block, embed, config, filter].into_iter().any(rejected)
        || channel.is_empty()
        || tenant.is_empty()
        || embed["id"] != channel
        || embed.get("url").is_some_and(|key| key != tenant)
        || filter["page"] != 1
        || filter.get("search").is_some_and(|v| v != "")
    {
        return None;
    }
    let root = source.ancestors().filter_map(ElementRef::wrap).last()?;
    verify_slot(root, channel, request, current)?;
    let cache = cache_literal(tail, path)?;
    let text = feed_text(&cache, channel, tenant)?;
    Some((text, Some(stamp.to_owned())))
}

fn verify_slot(
    root: ElementRef,
    channel: &str,
    request: &str,
    current: &super::Article,
) -> Option<()> {
    let mut slots = root.descendent_elements().filter(|e| {
        e.attr("id")
            .is_some_and(|s| s.starts_with("inline-blog-container-"))
    });
    let slot = slots.next()?;
    let mut headings = root
        .descendent_elements()
        .filter(|e| e.value().name() == "h1");
    let title = headings.next()?;
    let owner = slot
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "article")?;
    if slots.next().is_some()
        || headings.next().is_some()
        || slot.attr("id")?.strip_prefix("inline-blog-container-")? != channel
        || !slot.text().all(|s| s.trim().is_empty())
        || normalize(&title.text().collect::<String>()) != current.title
        || owner_layout::linked_heading(title)
        || title
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|n| n.value().name() == "article")
            != Some(owner)
        || [slot, title].into_iter().any(|e| {
            e.ancestors()
                .filter_map(ElementRef::wrap)
                .chain([e])
                .any(|v| {
                    owner_layout::uncertain_source(v, request)
                        || v.attr("popover").is_some()
                        || v.attr("role") == Some("tabpanel")
                        || ["data-story-url", "data-article-url"]
                            .iter()
                            .any(|k| v.attr(k).is_some_and(|s| s != request))
                })
        })
        || owner
            .descendent_elements()
            .any(|p| p.value().name() == "p" && p.text().any(|s| !s.trim().is_empty()))
    {
        return None;
    }
    // Replace only an empty result or a heading demonstrably from an aside.
    if !current.text.is_empty()
        && !root.descendent_elements().any(|n| {
            super::heading_tag(n.value().name())
                && normalize(&n.text().collect::<String>()) == current.text
                && n.ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|a| a.value().name() == "aside")
        })
    {
        return None;
    }
    Some(())
}

fn feed_text(cache: &Value, channel: &str, tenant: &str) -> Option<String> {
    let feeds = cache["live-blog-posts"].as_object()?;
    let wanted = serde_json::json!({"channelId":channel,"tenantKey":tenant});
    let mut matching = feeds
        .iter()
        .filter(|(key, _)| serde_json::from_str::<Value>(key).is_ok_and(|v| v == wanted));
    let (_, feed) = matching.next()?;
    let conflicts = |v: &Value| {
        rejected(v)
            || v.get("channelId").is_some_and(|id| id != channel)
            || v.get("tenantKey").is_some_and(|id| id != tenant)
    };
    if matching.next().is_some() || conflicts(feed) {
        return None;
    }
    let mut lines = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for post in feed["data"].as_array()? {
        if post["articleBody"].is_null() {
            continue;
        }
        if conflicts(post) || !ids.insert(post["id"].as_u64()?) {
            return None;
        }
        let body = post["articleBody"].as_str()?.trim();
        let headline = post["headline"].as_str().unwrap_or_default();
        if body.contains('<') || headline.contains('<') {
            return None;
        }
        // Related premium links sometimes appear as a trailing reading prompt.
        let text = body
            .rsplit_once("Read more of ")
            .filter(|(_, tail)| {
                tail.ends_with("piece below.") && tail.contains("Premium") && tail.len() <= 100
            })
            .map_or(body, |(text, _)| text);
        let text = normalize(text);
        if !text.is_empty() {
            let title = normalize(headline);
            lines.push(if title.is_empty() || text.starts_with(&title) {
                text
            } else {
                format!("{title}\n{text}")
            });
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n\n"))
}

// Consume only consecutive literal assignments after the primary record.
// A quoted string, comment or function call cannot install a feed.
fn cache_literal(mut tail: &str, path: &str) -> Option<Value> {
    if tail.matches("Fusion.contentCache=").count() != 1
        || tail.matches("\"live-blog-posts\"").count() != 1
    {
        return None;
    }
    while let Some(next) = tail.strip_prefix(';') {
        let (name, value) = next.trim_start().strip_prefix("Fusion.")?.split_once('=')?;
        if name == "lastModified" {
            // A semicolon is not a valid JSON number delimiter.
            let (number, rest) = value.split_at(value.find(';')?);
            number.trim().parse::<u64>().ok()?;
            tail = rest;
            continue;
        }
        if !matches!(name, "globalContentConfig" | "contentCache") {
            return None;
        }
        let mut stream = serde_json::Deserializer::from_str(value).into_iter::<Value>();
        let object = stream.next()?.ok()?;
        tail = value[stream.byte_offset()..].trim_start();
        if rejected(&object) {
            return None;
        }
        if name == "contentCache" {
            return tail.starts_with(';').then_some(object);
        }
        if !same_route(&object, path) {
            return None;
        }
    }
    None
}
