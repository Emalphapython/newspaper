use super::{conflicting_url, unpublished_or_restricted};
use crate::{hidden, normalize, open_graph, visible_heading};
use scraper::{ElementRef, Html};
use serde_json::Value;

// A streamed response can contain recommendations. Require the current
// route, component ID, public headline and publication to agree first.
pub(super) fn verified_body<'a>(
    doc: &Html,
    props: &'a Value,
    url: &str,
    title: &str,
) -> Option<&'a str> {
    let root = doc.root_element();
    let data = &props["initialArticleResponse"];
    let id = props["articleId"].as_str()?;
    let headline = normalize(data["title"].as_str()?);
    let route = url::Url::parse(url).ok()?;
    if route.scheme() != "https"
        || id.is_empty()
        || data["id"] != id
        || route.path_segments()?.next_back()? != id
        || open_graph(root, "og:url")? != url
        || conflicting_url(root, url)
        || data.get("url").is_some_and(|v| v != url)
        || unpublished_or_restricted(data)
        || data.get("status").is_some_and(|s| s != "published")
        || crate::date::resolve("", &[data["publishedAt"].as_str()?.to_owned()]).is_none()
        || headline.is_empty()
        || !title
            .strip_prefix(&headline)
            .is_some_and(|s| s.is_empty() || s.trim_start().starts_with(['|', '｜']))
    {
        return None;
    }
    let mut headings = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "h1");
    let h = headings.next()?;
    let segments = crate::stream::completed_segments(doc, &mut Default::default());
    if headings.next().is_some()
        || std::iter::once(h)
            .chain(h.ancestors().filter_map(ElementRef::wrap))
            .any(|e| hidden(e, true, &segments, false, false))
        || visible_heading(h, &segments) != headline
    {
        return None;
    }
    data["body"].as_str()
}

// Some published responses use bare text separated by line breaks. Require
// an independently visible lead and several lines of prose. Do not upgrade
// an outbound teaser, link list, or a widget to an article.
pub(super) fn line_break_body(
    doc: &Html,
    props: &Value,
    body: &str,
    url: &str,
    title: &str,
) -> bool {
    let data = &props["initialArticleResponse"];
    // Only the dedicated story component, with no additional layout or access props.
    if props.as_object().is_none_or(|obj| obj.len() != 2)
        || !data["link"].is_null()
        || !body.contains("<br")
    {
        return false;
    }
    // Do not use an unstructured response when a separate structured
    // publication could identify a different article or restrict access.
    if doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .any(super::public_copy::structured_script)
    {
        return false;
    }
    let Some(lead) = super::public_copy::lead(doc, url, title, data) else {
        return false;
    };
    let Some(h) = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "h1")
    else {
        return false;
    };
    if h.ancestors()
        .chain(h.descendants())
        .filter_map(ElementRef::wrap)
        .any(|e| e.value().name() == "template" || super::public_copy::conflicting_region(e, url))
    {
        return false;
    }
    let fragment = Html::parse_fragment(body);
    if !fragment.errors.is_empty() {
        return false;
    }
    let mut breaks = 0;
    let mut lines = 0;
    let mut prose = String::new();
    for node in fragment.root_element().children() {
        if let Some(text) = node.value().as_text() {
            if !text.contains("://") && text.chars().filter(|c| c.is_alphabetic()).nth(15).is_some()
            {
                lines += 1;
            }
            prose.push_str(text);
        } else if let Some(e) = ElementRef::wrap(node) {
            match e.value().name() {
                "br" if e.value().attrs().next().is_none() => breaks += 1,
                "img"
                    if prose.trim().is_empty()
                        && e.value().attrs().all(|(attr, _)| {
                            matches!(
                                attr,
                                "src" | "srcset" | "height" | "width" | "sizes" | "alt" | "loading"
                            )
                        }) => {}
                _ => return false,
            }
        } else {
            return false;
        }
    }
    breaks >= 2 && lines >= 3 && normalize(&prose).starts_with(&lead)
}
