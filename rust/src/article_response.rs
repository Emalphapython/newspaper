//! Offline extraction from caller-supplied public article responses.
use super::{
    date, embedded::unpublished_or_restricted, embedded_restricted, hidden_control, normalize,
    parse_document, recovery_locked, Article,
};
use scraper::Html;
use serde_json::Value;
use url::Url;

fn article_url(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    (url.scheme() == "https"
        && url.domain().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.query().is_none()
        && url.fragment().is_none())
    .then_some(url)
}

fn public_fragment(html: &str) -> Option<Html> {
    let doc = Html::parse_document(html);
    if embedded_restricted(&doc, html)
        || recovery_locked(&doc, html)
        || doc.root_element().descendent_elements().any(|e| {
            hidden_control(e)
                || matches!(
                    e.value().name(),
                    "script" | "template" | "noscript" | "style" | "meta"
                )
        })
    {
        return None;
    }
    Some(doc)
}

/// Parse one public WordPress REST post or an active Uzbekistan Parliament
/// post against the original page URL. No I/O or JavaScript execution.
/// The caller must verify the response's provenance and page access before
/// calling. Missing, restricted, mismatched and unsupported posts return None.
pub fn parse_response(json: &str, page_url: &str, language: &str) -> Option<Article> {
    validated(json, page_url, language, None)
}

/// Consult a trusted offline cache at most once, only for an empty article
/// with a unique publisher-declared JSON alternate. A miss or rejected response
/// retains the HTML result. Use inspect() for the unresolved candidate URL.
pub fn parse_with_cache<'a>(
    html: &str,
    page_url: &str,
    language: &str,
    lookup: impl FnOnce(&str) -> Option<&'a str>,
) -> Article {
    let super::Inspection { article, links } = super::inspect(html, page_url, language);
    let [target] = links.as_slice() else {
        return article;
    };
    let expected = target
        .trim_end_matches('/')
        .rsplit_once("/wp-json/wp/v2/posts/")
        .map(|(_, id)| id);
    let Some(mut recovered) =
        lookup(target).and_then(|raw| validated(raw, page_url, language, expected))
    else {
        return article;
    };
    if recovered.title.is_empty() {
        recovered.title = article.title;
    }
    if recovered.meta_lang.is_none() {
        recovered.meta_lang = article.meta_lang;
    }
    recovered
}

fn validated(
    json: &str,
    page_url: &str,
    language: &str,
    expected: Option<&str>,
) -> Option<Article> {
    if json.len() > 4 * 1024 * 1024 {
        return None;
    }
    let page = article_url(page_url)?;
    let item: Value = serde_json::from_str(json).ok()?;
    let id = item["id"].as_u64()?;
    if id == 0
        || expected
            .is_some_and(|wanted| item["type"] != "post" || wanted.parse::<u64>().ok() != Some(id))
        || unpublished_or_restricted(&item)
        || item
            .get("password")
            .is_some_and(|p| !p.is_null() && p != "")
    {
        return None;
    }
    let slug = item["slug"].as_str()?;
    if slug.is_empty() || page.path().trim_end_matches('/').rsplit('/').next()? != slug {
        return None;
    }
    let (title, html, stamp) = if item["type"] == "post" {
        let link = article_url(item["link"].as_str()?)?;
        if link.origin() != page.origin()
            || link.path().trim_end_matches('/') != page.path().trim_end_matches('/')
            || item["status"] != "publish"
            || item["content"]["protected"] != false
            || unpublished_or_restricted(&item["content"])
            || unpublished_or_restricted(&item["title"])
        {
            return None;
        }
        let title = item["title"]["rendered"].as_str()?;
        let title = normalize(
            &public_fragment(title)?
                .root_element()
                .text()
                .collect::<String>(),
        );
        if title.is_empty() {
            return None;
        }
        (
            title,
            item["content"]["rendered"].as_str()?,
            item["date"].as_str()?,
        )
    } else {
        // This API can return a blank title and no URL. Bind the slug to a known
        // news route rather than trusting a matching slug on another site.
        let path = page.path().trim_matches('/');
        if page.domain() != Some("parliament.gov.uz")
            || item["title"].as_str()?.contains('<')
            || !matches!(
                path.split('/').collect::<Vec<_>>().as_slice(),
                ["en" | "ru" | "uz" | "oz", "news", _]
            )
            || item["is_active"] != true
            || !item["status"].is_null()
            || !item["type"].is_null()
            || !item["url"].is_null()
        {
            return None;
        }
        (
            normalize(item["title"].as_str()?),
            item["content"].as_str()?,
            item["pub_date"].as_str()?,
        )
    };
    let dates = vec![stamp.to_owned()];
    let published = date::resolve("", &dates)?;
    let doc = public_fragment(&format!("<article>{html}</article>"))?;
    // Parse visible HTML directly. Do not re-enter state recovery via
    // another document embedded in the response.
    let mut article = parse_document(&doc, page_url, language, &Default::default(), false);
    if article.text.is_empty() || article.text == title || super::interstitial(&article.text) {
        return None;
    }
    article.title = title;
    article.dates = dates;
    article.publish_date = Some(published);
    Some(article)
}
