//! Recover explicit public article text from Next.js page data.
use super::embedded::{conflicting_url, next_data, unpublished_or_restricted};
use super::{hidden, normalize, open_graph, visible_heading};
use scraper::{ElementRef, Html};

// Only the page's primary article is eligible. Never recursively search cards,
// feeds or arbitrary app state. The caller checks document-level restrictions.
pub(super) fn recover(doc: &Html, html: &str, request: &str) -> Option<String> {
    if !html.contains("articleBody")
        && !html.contains(r#""newsDetails""#)
        && !html.contains(r#""post""#)
        && !html.contains("/[articleId]")
        && !html.contains(r#""articleDetailData""#)
    {
        return None;
    }
    let root = doc.root_element();
    let data = next_data(root)?;
    let page = &data["props"]["pageProps"];
    let route = data["page"].as_str();
    let numeric_route = route
        .and_then(|path| path.strip_suffix("/[articleId]"))
        .filter(|_| page.get("article").is_none());
    let article = match route {
        Some("/[uuid]") => &page["newsDetails"],
        Some("/post/[slug]") => &page["post"],
        _ if numeric_route.is_some() => &page["data"],
        _ => &page["article"],
    };
    if (!request.is_empty() && article.get("url").is_some_and(|value| value != request))
        || data.get("isFallback").is_some_and(|flag| flag != false)
        || [&data, &data["props"], page, article]
            .into_iter()
            .any(|item| {
                unpublished_or_restricted(item)
                    || item.get("status").is_some_and(|s| s != "published")
            })
    {
        return None;
    }

    if let Some(prefix) = route
        .and_then(|s| s.strip_suffix("/[id]"))
        .filter(|_| page.get("articleDetailData").is_some() && page.get("article").is_none())
    {
        return public_detail(doc, request, prefix, &data);
    }
    if let Some(prefix) = numeric_route {
        return numeric_article(root, request, prefix, &data, article);
    }

    let url = open_graph(root, "og:url")?;
    let title = open_graph(root, "og:title")?.trim();
    let canonical = url::Url::parse(url).ok()?;
    if canonical.scheme() != "https" || title.is_empty() || conflicting_url(root, url) {
        return None;
    }
    let mut headings = root
        .descendent_elements()
        .filter(|e| e.value().name() == "h1");
    let heading = headings.next();
    if let Some(h) = heading {
        let empty = Default::default();
        if headings.next().is_some()
            || std::iter::once(h)
                .chain(h.ancestors().filter_map(ElementRef::wrap))
                .any(|e| hidden(e, true, &empty, false, false))
            || visible_heading(h, &empty) != title
        {
            return None;
        }
    }

    // Client-only routes have no heading. Require the request, router query,
    // primary record and public page metadata to independently agree.
    if matches!(route, Some("/[uuid]" | "/post/[slug]")) {
        if data["isFallback"] != false || article["title"] != title {
            return None;
        }
        let content = article["content"].as_str()?;
        let description = normalize(open_graph(root, "og:description")?);
        description.chars().nth(59)?;
        let requested = url::Url::parse(request).ok()?;
        if route == Some("/[uuid]") {
            // Some wire services publish a site-wide og:url. Only accept
            // their article if the entire copy is also public in the head.
            let id = article["uuid"].as_str()?;
            let host = requested.host_str()?;
            if id.is_empty()
                || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                || data["query"]["uuid"] != id
                || requested.scheme() != "https"
                || requested.path().strip_prefix('/')? != id
                || (url != request
                    && (canonical.path() != "/"
                        || canonical.host_str()? != host.strip_prefix("www.").unwrap_or(host)))
                || article["published_at"].as_u64()? == 0
                || normalize(content) != description
            {
                return None;
            }
            return plain_body(content);
        }

        let slug = article["slug"].as_str()?;
        if slug.is_empty()
            || slug.contains('/')
            || data["query"]["slug"] != slug
            || request != url
            || requested.path().strip_prefix("/post/")? != slug
            || open_graph(root, "og:type")? != "article"
            || page["preview"] != false
            || super::date::resolve("", &[article["date"].as_str()?.to_owned()]).is_none()
        {
            return None;
        }
        let body = super::public_body(content, "");
        return (body.contains("\n\n") && normalize(&body).starts_with(&description))
            .then_some(body);
    }

    if heading.is_none()
        || canonical.path().trim_matches('/').is_empty()
        || open_graph(root, "og:type")? != "article"
        || article["url"] != url
        || article["headline"] != title
        || article["isAccessibleForFree"] != true
        || article["status"] != "published"
    {
        return None;
    }
    plain_body(article["articleBody"].as_str()?)
}

fn plain_body(text: &str) -> Option<String> {
    if text.contains(['<', '>', '{', '}']) || text.trim().chars().nth(79).is_none() {
        return None;
    }
    Some(
        text.lines()
            .map(normalize)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"),
    )
}

// The only h1 may belong to an app promotion. Require independent head metadata
// and a route-bound primary record before reading this layout's HTML fragment.
fn numeric_article(
    root: ElementRef,
    request: &str,
    prefix: &str,
    state: &serde_json::Value,
    article: &serde_json::Value,
) -> Option<String> {
    let id = article["id"].as_u64()?;
    let route = format!("{prefix}/{id}");
    let page = url::Url::parse(request).ok()?;
    if id == 0
        || page.scheme() != "https"
        || page.path() != route
        || page.query().is_some()
        || page.fragment().is_some()
        || state["query"]["articleId"].as_str()? != id.to_string()
        || state["isFallback"] != false
        || article.get("protected").is_some_and(|v| v != false)
        || super::date::resolve("", &[article["datePublic"].as_str()?.to_owned()]).is_none()
    {
        return None;
    }
    let head = root.child_elements().find(|e| e.value().name() == "head")?;
    let metadata = |key: &str| {
        let mut entries = head.child_elements().filter(|e| {
            e.value().name() == "meta"
                && (e.attr("property") == Some(key) || e.attr("name") == Some(key))
        });
        let value = entries.next()?.attr("content")?;
        entries
            .all(|e| e.attr("content") == Some(value))
            .then_some(value)
    };
    let canonical = metadata("og:url")?;
    let title = article["title"].as_str()?.trim();
    let page_title = head
        .child_elements()
        .find(|e| e.value().name() == "title")?;
    let page_title = page_title.text().collect::<String>();
    let lead = normalize(article["lead"].as_str()?);
    // Some publishers append a comma and headline slug to the numeric public URL.
    let same_url = canonical == request
        || canonical
            .strip_prefix(request)?
            .strip_prefix(',')
            .is_some_and(|slug| {
                !slug.is_empty() && slug.chars().all(|c| c.is_alphanumeric() || c == '-')
            });
    if !same_url
        || conflicting_url(root, canonical)
        || !matches!(metadata("og:type")?, "article" | "website")
        || title.is_empty()
        || !page_title.split(" | ").any(|part| part.trim() == title)
        || metadata("og:title")?.trim() != title
        || lead.contains(['<', '>'])
        || lead.chars().nth(59).is_none()
        || normalize(metadata("og:description")?) != lead
    {
        return None;
    }
    let content = article["content"].as_str()?;
    let body = super::public_body(content, "");
    if !body.contains("\n\n") || body.chars().nth(99).is_none() {
        return None;
    }
    if normalize(&body).starts_with(&lead) {
        Some(body)
    } else {
        Some(format!("{lead}\n\n{body}"))
    }
}

// A detail view may ship the whole public story as plain text beside paid
// previews. Only the route's primary record and public NewsArticle can agree
// on identity, publication, access and the opening lines.
fn public_detail(
    doc: &Html,
    request: &str,
    path: &str,
    data: &serde_json::Value,
) -> Option<String> {
    use super::embedded;
    let page = &data["props"]["pageProps"];
    let detail = &page["articleDetailData"];
    let copy = &detail["article"];
    let story = &copy["article"];
    let id = story["id"].as_u64()?;
    let requested = url::Url::parse(request).ok()?;
    if id == 0
        || data["isFallback"] != false
        || requested.scheme() != "https"
        || data["query"]["id"].as_str()? != id.to_string()
        || page["id"] != data["query"]["id"]
        || requested.path() != format!("{path}/{id}")
        || requested.query().is_some()
        || requested.fragment().is_some()
        || story["free"] != true
        || copy["all_read"] != true
    {
        return None;
    }
    let root = doc.root_element();
    let blocked = |node: ElementRef| {
        std::iter::once(node)
            .chain(node.ancestors().filter_map(ElementRef::wrap))
            .any(|e| super::hidden_control(e) || embedded::conflicting_region(e, request))
    };
    let mut scripts = root
        .descendent_elements()
        .filter(|e| embedded::structured_script(*e));
    let script = scripts.next()?;
    let raw = script.text().next()?;
    if scripts.next().is_some()
        || raw.len() > 256 * 1024
        || blocked(script)
        || blocked(
            root.descendent_elements()
                .find(|e| e.attr("id") == Some("__NEXT_DATA__"))?,
        )
    {
        return None;
    }
    let published: serde_json::Value = serde_json::from_str(raw).ok()?;
    let date = published["datePublished"].as_str()?;
    let title = open_graph(root, "og:title")?;
    let headline = published["headline"].as_str()?;
    if published["@type"] != "NewsArticle"
        || published["url"] != request
        || published["isAccessibleForFree"] != true
        || story["created_at"] != date
        || super::date::resolve("", &[date.to_owned()]).is_none()
        || [data, &data["props"], page, detail, copy, story, &published]
            .into_iter()
            .any(|v| {
                embedded::disputed_state(v)
                    || v.get("url").is_some_and(|u| u != request)
                    || ["headline", "title"]
                        .iter()
                        .any(|k| v.get(k).is_some_and(|v| v != headline && v != title))
                    || ["protected", "isMembersOnly"]
                        .iter()
                        .any(|k| v.get(k).is_some_and(|b| b != false))
            })
    {
        return None;
    }
    let mut headings = root.descendent_elements().filter(|e| {
        e.value().name() == "h1"
            && e.ancestors()
                .filter_map(ElementRef::wrap)
                .any(|a| a.value().name() == "article")
    });
    let heading = headings.next()?;
    if headings.next().is_some()
        || headline.is_empty()
        || title.split(" - ").next()? != headline
        || visible_heading(heading, &Default::default()) != headline
        || blocked(heading)
    {
        return None;
    }
    let description = embedded::verified_lead(doc, request, title, &published)?;
    let lead = description.trim_end_matches('…');
    let text = plain_body(copy["content_html"].as_str()?)?;
    (published["description"] == description
        && embedded::unique_meta(root, request, "description")? == description
        && lead.chars().nth(39).is_some()
        && story["content_summary"].as_str()?.trim_end_matches('…') == lead
        && normalize(&text)
            .strip_prefix(lead)?
            .chars()
            .nth(39)
            .is_some())
    .then_some(text)
}
