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
