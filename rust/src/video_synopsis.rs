use super::{hidden, normalize, open_graph, visible_heading};
use scraper::{ElementRef, Html};

// An abbreviated month can make a publication line score as a sentence.
// Only a separately verified video synopsis may replace this exact form.
pub(super) fn publication_only(text: &str) -> bool {
    static TIME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)^Published:\s+[a-z]{3,9}\.?\s+[0-9]{1,2},\s+[0-9]{4}\s+at\s+[0-9]{1,2}:[0-9]{2}\s+[AP]M\s+[A-Z]{2,5}(?:\s*\|\s*Updated:\s+[0-9]+\s+(?:minutes?|hours?|days?)\s+ago)?$",
        ).unwrap()
    });
    text.len() <= 128 && TIME.is_match(text)
}

fn public(e: ElementRef) -> bool {
    std::iter::once(e)
        .chain(e.ancestors().filter_map(ElementRef::wrap))
        .all(|n| {
            if super::unrelated_detail(n) || super::restricted_region(n) {
                return false;
            }
            !hidden(n, true, &Default::default(), false, false)
                || (n.value().name() == "div"
                    && n.attr("class") == Some("main")
                    && n.attr("id") == Some("ad_portal")
                    && !super::hidden_control(n)
                    && e.ancestors()
                        .filter_map(ElementRef::wrap)
                        .take_while(|a| *a != n)
                        .any(|a| a.value().name() == "article"))
        })
}

// A syndicated video can have a different canonical publisher. Require
// the same path and an exact match between visible copy and video data.
pub(super) fn extract(doc: &Html, url: &str) -> Option<String> {
    let root = doc.root_element();
    let nodes = || root.descendants().filter_map(ElementRef::wrap);
    let title = open_graph(root, "og:title")?;
    let lead = open_graph(root, "og:description")?.trim_end_matches(['.', '…', ' ']);
    let url = url.trim_end_matches('/');
    let path = url.split_once("://")?.1.split_once('/')?.1;
    if !matches!(path.split('/').next()?, "video" | "videos")
        || open_graph(root, "og:url")?.trim_end_matches('/') != url
        || lead.chars().nth(39).is_none()
        || title.trim().is_empty()
    {
        return None;
    }
    let mut headings = nodes().filter(|e| e.value().name() == "h1");
    let heading = headings.next()?;
    if headings.next().is_some()
        || !public(heading)
        || visible_heading(heading, &Default::default()) != title
    {
        return None;
    }
    let mut found = None;
    for e in nodes() {
        if e.attr("rel") == Some("canonical")
            && e.attr("href")?
                .trim_end_matches('/')
                .split_once("://")?
                .1
                .split_once('/')?
                .1
                != path
        {
            return None;
        }
        if e.value().name() != "script"
            || e.attr("type") != Some("application/ld+json")
            || e.attr("src").is_some()
        {
            continue;
        }
        let raw = e.text().next()?;
        if raw.len() > 262144 || !raw.contains("VideoObject") {
            continue;
        }
        let data: serde_json::Value = serde_json::from_str(raw).ok()?;
        for video in data
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(&data))
        {
            if video["@type"] != "VideoObject" {
                continue;
            }
            if found.is_some() || video["name"] != title || super::embedded::restricted_part(video)
            {
                return None;
            }
            found = Some(normalize(video["description"].as_str()?));
        }
    }
    let summary = found?;
    if !summary.starts_with(lead) {
        return None;
    }
    nodes()
        .filter(|e| matches!(e.value().name(), "p" | "figcaption"))
        .find(|e| {
            public(*e)
                && super::filtered_text(*e, |child| {
                    super::unrelated_detail(child)
                        || super::restricted_region(child)
                        || hidden(child, true, &Default::default(), false, false)
                }) == summary
        })
        .map(|_| summary)
}
