//! Additional corroboration for material without ordinary article paragraphs.
//! A matching field is not sufficient if there is a second, conflicting one.
use crate::normalize;
use scraper::{ElementRef, Html};
use serde_json::Value;

pub(crate) fn structured_script(e: ElementRef) -> bool {
    super::active_script(e)
        && e.attr("type").is_some_and(|t| {
            t.split(';')
                .next()
                .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/ld+json"))
        })
}

pub(crate) fn conflicting_region(e: ElementRef, url: &str) -> bool {
    crate::restricted_region(e) || conflicting_attributes(e, url)
}

pub(crate) fn conflicting_attributes(e: ElementRef, url: &str) -> bool {
    matches!(
        e.value().name(),
        "aside" | "nav" | "footer" | "form" | "dialog" | "a" | "button" | "noscript"
    ) || conflicting_labels(e, url)
}

// A link or publication footer may supply identity evidence even when
// it cannot supply body text. Respect the same labels on those nodes.
pub(crate) fn conflicting_labels(e: ElementRef, url: &str) -> bool {
    crate::noneditorial_attributes(e)
        || crate::id_or_class(e).any(|s| {
            s.split(['-', '_', ' ']).any(|word| {
                matches!(
                    word.to_ascii_lowercase().as_str(),
                    "draft"
                        | "private"
                        | "preview"
                        | "related"
                        | "unpublished"
                        | "restricted"
                        | "sponsored"
                        | "promoted"
                )
            })
        })
        || e.value().attrs().any(|(key, value)| match key {
            "data-draft" | "data-private" | "data-preview" | "data-hidden" => {
                !matches!(value, "false" | "0")
            }
            "data-published" => !matches!(value, "true" | "1"),
            "data-status" => value != "published",
            "itemid" | "data-page-url" | "data-url" => value != url,
            _ => false,
        })
}

pub(crate) fn unique_meta<'a>(root: ElementRef<'a>, url: &str, name: &str) -> Option<&'a str> {
    let mut aliases = root.descendants().filter_map(ElementRef::wrap).filter(|e| {
        e.value().name() == "meta"
            && ["property", "name"]
                .iter()
                .any(|k| e.attr(k).is_some_and(|v| v.eq_ignore_ascii_case(name)))
    });
    let e = aliases.next()?;
    if conflicting_region(e, url)
        || aliases.next().is_some()
        || e.ancestors()
            .filter_map(ElementRef::wrap)
            .any(|n| matches!(n.value().name(), "template" | "noscript"))
    {
        return None;
    }
    e.attr("content")
}

pub(crate) fn lead(doc: &Html, url: &str, title: &str, data: &Value) -> Option<String> {
    let root = doc.root_element();
    let nodes = || root.descendants().filter_map(ElementRef::wrap);
    let meta = |name: &str| unique_meta(root, url, name);
    let entity = &data["mainEntityOfPage"];
    let entity_matches = match entity {
        Value::String(v) => v == url,
        Value::Object(v) => {
            ["url", "@id"].iter().any(|k| v.contains_key(*k))
                && ["url", "@id"]
                    .iter()
                    .all(|k| v.get(*k).is_none_or(|u| u == url))
        }
        Value::Null => true,
        _ => false,
    };
    if !url.starts_with("https://")
        || title.is_empty()
        || meta("og:url")? != url
        || normalize(meta("og:title")?) != title
        || super::conflicting_url(root, url)
        || nodes().any(|e| {
            e.value().name() == "meta"
                && e.attr("name") == Some("access")
                && !matches!(e.attr("content"), Some("public" | "free"))
        })
        // An unselected text-only article or a competing accessible
        // headline can be the live story. Do not guess between them.
        || nodes().any(|e| {
            (e.attr("role")==Some("heading") && e.attr("aria-level")==Some("1"))
            || (matches!(e.value().name(),"article"|"section") && e.children().any(|n|
                n.value().as_text().is_some_and(|s|s.chars().filter(|c|c.is_alphabetic()).nth(19).is_some())))
        })
        || !entity_matches
        || data.get("canonicalUrl").is_some_and(|v| v != url)
        || data.get("isPublic").is_some_and(|v| v != true)
        || !data["deletedAt"].is_null()
        || !data["articleBody"].is_null()
        || [
            "isDeleted",
            "requiresLogin",
            "isMembersOnly",
            "isRestricted",
            "isExternalContent",
        ]
        .iter()
        .any(|k| {
            data.get(*k)
                .is_some_and(|v| !v.is_null() && v != false && v != 0)
        })
        || nodes().filter(|e| e.value().name() == "title").any(|e| {
            let label = normalize(&e.text().collect::<String>());
            !label.contains(title) && !title.contains(&label)
        })
    {
        return None;
    }
    let lead = normalize(meta("og:description")?);
    lead.chars().nth(39)?;
    Some(lead)
}
