//! Locate a publisher's declared JSON alternate without requesting it.
//! A candidate is neither a verified article nor permission to fetch one.
//! A network client must independently enforce destination, DNS, redirects,
//! credentials and access policy, then verify the response's story identity.
use super::{embedded_restricted, hidden_control, recovery_locked};
use scraper::{ElementRef, Html};
use url::Url;

/// Return zero or one same-origin article links. Conflicting declarations
/// produce no candidate. Never synthesize routes from slugs or script names.
pub fn discover(html: &str, page_url: &str) -> Vec<String> {
    discover_in(&Html::parse_document(html), html, page_url)
}

pub(crate) fn discover_in(doc: &Html, html: &str, page_url: &str) -> Vec<String> {
    candidate(doc, html, page_url).into_iter().collect()
}

fn alternate(e: ElementRef) -> bool {
    e.value().name() == "link"
        && e.attr("rel")
            .is_some_and(|r| r.trim().eq_ignore_ascii_case("alternate"))
        && e.attr("type")
            .and_then(|s| s.split(';').next())
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"))
        && e.attr("hreflang").is_none()
        && !hidden_control(e)
}

fn clean(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.domain().is_some_and(|d| {
            d.contains('.')
                && !d.ends_with('.')
                && !matches!(
                    d.rsplit('.').next(),
                    Some("localhost" | "internal" | "local" | "lan" | "home")
                )
        })
}

fn article_path(target: &str, page: &str, article: bool) -> bool {
    let path = target.trim_end_matches('/');
    if let Some((_, id)) = path.rsplit_once("/wp-json/wp/v2/posts/") {
        return id.bytes().all(|c| c.is_ascii_digit()) && id.parse::<u64>().is_ok_and(|n| n > 0);
    }
    if !article {
        return false;
    }
    let route = page.trim_end_matches('/');
    let stem = path.strip_suffix(".json").unwrap_or(path);
    if stem != path && stem == route {
        return true;
    }
    let mut parts = stem.rsplit('/');
    let Some(slug) = parts.next() else {
        return false;
    };
    matches!(
        parts.next(),
        Some("article" | "articles" | "posts" | "stories" | "news")
    ) && !slug.is_empty()
        && route.rsplit('/').next() == Some(slug)
}

fn candidate(doc: &Html, html: &str, page_url: &str) -> Option<String> {
    let head = doc
        .root_element()
        .child_elements()
        .find(|e| e.value().name() == "head")?;
    if !head.child_elements().any(alternate) || hidden_control(head) {
        return None;
    }
    let page = Url::parse(page_url).ok()?;
    if !clean(&page) || page.path().trim_matches('/').is_empty() {
        return None;
    }
    let mut article = false;
    let mut found: Option<Url> = None;
    for e in head.child_elements() {
        let prop = e.attr("property").unwrap_or_default();
        let is_meta = e.value().name() == "meta";
        if e.value().name() == "base" && e.attr("href").is_some() {
            return None;
        }
        if is_meta && prop.eq_ignore_ascii_case("og:type") {
            if !e.attr("content")?.trim().eq_ignore_ascii_case("article") {
                return None;
            }
            article = true;
        }
        let canonical = e.value().name() == "link"
            && e.attr("rel")
                .is_some_and(|s| s.trim().eq_ignore_ascii_case("canonical"));
        if canonical || is_meta && prop.eq_ignore_ascii_case("og:url") {
            let source = page
                .join(e.attr(if canonical { "href" } else { "content" })?)
                .ok()?;
            if source.origin() != page.origin()
                || source.path().trim_end_matches('/') != page.path().trim_end_matches('/')
            {
                return None;
            }
        }
        if !alternate(e) {
            continue;
        }
        let href = e.attr("href")?;
        if href.len() > 4096
            || href.contains(['\\', '%', '@'])
            || href.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return None;
        }
        let url = page.join(href).ok()?;
        if !clean(&url)
            || url.origin() != page.origin()
            || url.fragment().is_some()
            || url.query().is_some()
            || url.path() == page.path()
            || found.as_ref().is_some_and(|u| u != &url)
        {
            return None;
        }
        found = Some(url);
    }
    let url = found?;
    if !article_path(url.path(), page.path(), article)
        || doc.root_element().descendent_elements().any(|e| {
            e.attr("data-testid") == Some("doc-draft")
                || (matches!(e.value().name(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
                    && super::normalize(&e.text().collect::<String>())
                        .eq_ignore_ascii_case("protected content"))
        })
        || recovery_locked(doc, html)
        || embedded_restricted(doc, html)
    {
        return None;
    }
    Some(url.into())
}
