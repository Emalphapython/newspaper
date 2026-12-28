//! Read the primary story and only the feed it explicitly embeds.
use super::{
    embedded::{active_script, conflicting_url, disputed_state},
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
    if parsed.scheme() != "https"
        || conflicting_url(root, url)
        || canonical.next()?.attr("href")? != url
        || canonical.next().is_some()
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
        return live_coverage(source, &story, &parsed, request, current, tail);
    }
    if !same_url {
        return None;
    }
    if story.get("elements").is_some() {
        return public_continuation(source, &story, &parsed, current).map(|body| (body, None));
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

fn public_continuation(
    source: ElementRef,
    story: &Value,
    url: &url::Url,
    current: &super::Article,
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
    if body.len() <= current.text.len() {
        return None;
    }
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
        if ["uri", "website_url"]
            .iter()
            .any(|k| object["query"].get(*k).is_some_and(|s| s != path))
        {
            return None;
        }
    }
    None
}
