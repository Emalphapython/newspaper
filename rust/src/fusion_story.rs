//! Read the publisher's primary story literal, never the related-story cache.
use super::{
    embedded::{active_script, conflicting_url, disputed_state},
    normalize, open_graph,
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
) -> Option<String> {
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
        || request.trim_end_matches('/') != url.trim_end_matches('/')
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
    let mut stream = serde_json::Deserializer::from_str(literal).into_iter::<Value>();
    let story = stream.next()?.ok()?;
    let path = parsed.path();
    let id = story["_id"].as_str()?;
    if !literal[stream.byte_offset()..]
        .trim_start()
        .starts_with(';')
        || rejected(&story)
        || story["type"] != "story"
        || id.len() < 10
        || path.trim_end_matches('/').rsplit('/').next() != Some(id)
    {
        return None;
    }
    if story.get("elements").is_some() {
        return public_continuation(source, &story, &parsed, current);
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
    .then(|| paragraphs.join("\n\n"))
}

// Some layouts show only an introduction. Use the publisher's full, public
// record when both representations identify the same story. A subscription
// widget elsewhere on the page does not make the record private.
fn public_continuation(
    source: ElementRef,
    story: &Value,
    url: &url::Url,
    current: &super::Article,
) -> Option<String> {
    let headline = story["headline"].as_str()?;
    let root = source.ancestors().filter_map(ElementRef::wrap).last()?;
    if story["contentCode"] != "free"
        || story["isPublished"] != true
        || story["canonicalUrl"] != url.path()
        || story["websiteUrl"] != url.path()
        || story.get("id").is_some_and(|id| *id != story["_id"])
        || story["headlines"]
            .get("basic")
            .is_some_and(|title| title != headline)
        || current.title.is_empty()
        || current.text.is_empty()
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
                && item.get("url").is_none_or(|v| v == url.as_str())
                && item["mainEntityOfPage"]["@id"] == url.as_str()
        }) != Some(true)
    {
        return None;
    }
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
