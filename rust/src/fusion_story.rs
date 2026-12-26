//! Read the publisher's story literal only when its article layout failed.
use super::{
    embedded::{active_script, unpublished_or_restricted},
    normalize, open_graph,
};
use scraper::{ElementRef, Html};
use serde_json::Value;

fn rejected(v: &Value) -> bool {
    unpublished_or_restricted(v)
        || v.get("content_restrictions").is_some()
        || v.get("status").is_some_and(|s| s != "published")
}

pub(super) fn recover(doc: &Html, request: &str) -> Option<String> {
    let root = doc.root_element();
    let elements = || root.descendants().filter_map(ElementRef::wrap);
    if open_graph(root, "og:type")? != "article"
        || !elements().any(|e| {
            e.attr("data-fusion-message") == Some("Could not render component [layouts:article]")
        })
    {
        return None;
    }
    let url = open_graph(root, "og:url")?;
    let parsed = url::Url::parse(url).ok()?;
    let mut canonical =
        elements().filter(|e| e.value().name() == "link" && e.attr("rel") == Some("canonical"));
    if parsed.scheme() != "https"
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
    let script = scripts.next()?.text().next()?;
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
        || story["subtype"] != "default"
        || story["canonical_url"] != path
        || story["website_url"] != path
        || id.len() < 10
        || path.trim_end_matches('/').rsplit('/').next() != Some(id)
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
