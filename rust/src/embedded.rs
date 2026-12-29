use crate::normalize;
use scraper::{ElementRef, Html};

// A public article may still have subscriber-only sections. JSON nesting
// is bounded by serde_json's default recursion limit.
pub(super) fn restricted_part(item: &serde_json::Value) -> bool {
    item.get("isAccessibleForFree")
        .is_some_and(|v| v != true && v != "true")
        || [
            "requiresSubscription",
            "requires_subscription",
            "isSubscriberOnly",
            "is_subscriber_only",
            "is_premium",
            "is_paid",
            "is_paywalled",
            "is_locked",
            "isPaid",
            "locked",
            "isLocked",
            "isPremium",
            "isPaywalled",
            "sponsored",
            "isSponsored",
        ]
        .iter()
        .any(|key| {
            item.get(*key)
                .is_some_and(|v| v != false && v != 0 && v != "false" && v != "0")
        })
        || match &item["hasPart"] {
            serde_json::Value::Array(parts) => parts.iter().any(restricted_part),
            part @ serde_json::Value::Object(_) => restricted_part(part),
            _ => false,
        }
}

pub(super) fn active_script(e: ElementRef) -> bool {
    e.value().name() == "script"
        && e.attr("src").is_none()
        && !e
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|parent| parent.value().name() == "template")
}

// HTML and JSON can spell the same non-ASCII slug differently. Leave
// escaped ASCII delimiters such as %2F intact so paths cannot collapse.
fn slug_bytes(path: &str) -> impl Iterator<Item = u8> + '_ {
    let mut bytes = path.as_bytes().iter();
    std::iter::from_fn(move || {
        let byte = *bytes.next()?;
        if byte == b'%' {
            if let Some(value) = bytes
                .as_slice()
                .get(..2)
                .and_then(|pair| std::str::from_utf8(pair).ok())
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                .filter(|v| !v.is_ascii())
            {
                bytes.nth(1);
                return Some(value);
            }
        }
        Some(byte)
    })
}

// Recurring headlines can match yesterday's copy. Compare concrete article
// paths only when the publisher's page tags agree. The request may redirect,
// and a site root or fragment alone does not identify a particular report.
fn stale_article(doc: &Html, item: &serde_json::Value) -> bool {
    fn route(url: &str) -> Option<(&str, &str)> {
        let (scheme, rest) = url.trim().split_once("://")?;
        if !matches!(scheme, "https" | "http") {
            return None;
        }
        let (host, path) = rest.split(['?', '#']).next()?.split_once('/')?;
        let path = path.trim_end_matches('/');
        (!host.is_empty() && !path.is_empty()).then_some((host, path))
    }
    let page = &item["mainEntityOfPage"];
    [item["url"].as_str(), page.as_str(), page["@id"].as_str()]
        .into_iter()
        .flatten()
        .filter_map(route)
        .any(|(host, path)| {
            let root = doc.root_element();
            let Some((site, current)) = super::open_graph(root, "og:url").and_then(route) else {
                return false;
            };
            site.eq_ignore_ascii_case(host)
                && slug_bytes(path).ne(slug_bytes(current))
                && root.descendants().filter_map(ElementRef::wrap).any(|e| {
                    e.value().name() == "link"
                        && e.attr("rel") == Some("canonical")
                        && e.attr("href").and_then(route) == Some((site, current))
                })
        })
}

pub(super) enum ArticleRecord<T> {
    Missing,
    Single(T),
    Conflict,
}

// Only a single article record can establish the owner of a report.
// Leave adjacent cards and metadata about other page components out.
fn article_record<T>(
    doc: &Html,
    field: &str,
    read: impl Fn(&serde_json::Value, &[serde_json::Value]) -> Option<T>,
) -> ArticleRecord<T> {
    use ArticleRecord::*;
    let mut candidate = None;
    for script in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| public_copy::structured_script(*e))
    {
        let Some(json) = script
            .text()
            .next()
            .filter(|s| s.len() <= 256 * 1024 && s.contains(field))
        else {
            continue;
        };
        let Ok(root) = serde_json::from_str::<serde_json::Value>(json) else {
            continue;
        };
        let entries = root
            .as_array()
            .or_else(|| root["@graph"].as_array())
            .map_or(std::slice::from_ref(&root), Vec::as_slice);
        for item in entries {
            if !matches!(
                item["@type"].as_str(),
                Some("NewsArticle" | "Article" | "ReportageNewsArticle")
            ) {
                continue;
            }
            if candidate.is_some() || restricted_part(item) || stale_article(doc, item) {
                return Conflict;
            }
            candidate = read(item, entries);
            if candidate.is_none() {
                return Conflict;
            }
        }
    }
    candidate.map_or(Missing, Single)
}

// A missing article record leaves the visible page as evidence. A conflicting
// article record cannot be treated as missing, even if the page title matches.
pub(super) fn matching_report(doc: &Html, name: &str, url: &str) -> ArticleRecord<Option<String>> {
    matching_article(doc, name, url, "headline", |item, _, _| {
        Some(item["articleBody"].as_str().map(str::to_owned))
    })
}

fn same_record_id(item: &serde_json::Value, url: &str) -> Option<()> {
    // A site-root fragment can identify a schema node. A
    // concrete article permalink must agree with this page.
    if let Some(id) = item.get("@id") {
        let request = url::Url::parse(url).ok()?;
        let mut target = request.join(id.as_str()?).ok()?;
        target.set_fragment(None);
        if matches!(target.scheme(), "http" | "https")
            && (target.path() != "/" || target.query().is_some())
            && !same_article_address(request.as_str(), target.as_str())
        {
            return None;
        }
    }
    Some(())
}

pub(super) fn confirms_titles(
    page: &super::layout_recovery::Page,
    displayed: &str,
    social: &str,
    lead: &str,
) -> bool {
    !page.url.is_empty()
        && page.agrees("og:type", true, |v| v == "article")
        && page.agrees("og:url", true, |v| v == page.url)
        && page.agrees("og:title", true, |v| v == social)
        && page.agrees("og:description", true, |v| v == lead)
        && page.agrees("description", false, |v| v == lead)
        && page.agrees("access", false, |v| matches!(v, "public" | "free"))
        && page.permits_recovery()
        && matches!(
            matching_article(
                page.doc,
                displayed,
                page.url,
                "Article",
                |item, _, addressed| {
                    same_record_id(item, page.url)?;
                    (addressed
                        && item["isAccessibleForFree"] == true
                        && item["alternativeHeadline"] == social
                        && item["description"] == lead)
                        .then_some(())
                }
            ),
            ArticleRecord::Single(())
        )
}

// Check even records that omit the headline. A second timestamped story
// on the page makes a clock ambiguous. Require an explicit page address.
pub(super) fn matching_publication(doc: &Html, name: &str, url: &str) -> ArticleRecord<String> {
    matching_article(doc, name, url, "Article", |item, _, addressed| {
        if !addressed {
            return None;
        }
        if let Some(id) = item.get("@id") {
            let address = id.as_str()?.split('#').next()?;
            if !same_article_address(url, address) {
                return None;
            }
        }
        item["datePublished"].as_str().map(str::to_owned)
    })
}

fn same_article_address(url: &str, address: &str) -> bool {
    address == url
        || (!url.is_empty()
            && !url.contains(['?', '#'])
            && address.trim_end_matches('/') == url.trim_end_matches('/'))
}

// Never copy a caption out of JSON. An image declared by the article can
// contradict the visible figure, including via an in-graph reference.
pub(super) fn matching_cover(
    doc: &Html,
    name: &str,
    url: &str,
    src: &str,
    caption: &str,
) -> ArticleRecord<()> {
    matching_article(doc, name, url, "Article", |item, entries, addressed| {
        if !addressed || item.get("thumbnailUrl").is_some_and(|t| t != src) {
            return None;
        }
        let Some(image) = item.get("image") else {
            return Some(());
        };
        if image.is_string() {
            return (image == src).then_some(());
        }
        let mut photo = image;
        if let Some(id) = image.get("@id") {
            let mut matches = entries
                .iter()
                .filter(|e| e["@type"] == "ImageObject" && e["@id"] == *id);
            photo = matches.next()?;
            if matches.next().is_some() {
                return None;
            }
        }
        if restricted_part(photo)
            || disputed_state(photo)
            || photo
                .get("caption")
                .is_some_and(|t| t.as_str().is_none_or(|s| normalize(s) != caption))
        {
            return None;
        }
        let mut links = [photo.get("url"), photo.get("contentUrl")]
            .into_iter()
            .flatten()
            .peekable();
        links.peek()?;
        links.all(|s| s == src).then_some(())
    })
}

fn matching_article<T>(
    doc: &Html,
    name: &str,
    url: &str,
    filter: &str,
    read: impl Fn(&serde_json::Value, &[serde_json::Value], bool) -> Option<T>,
) -> ArticleRecord<T> {
    let same_page = |v: &str| same_article_address(url, v);
    let root = doc.root_element();
    let address = super::open_graph(root, "og:url").unwrap_or(url);
    if !same_page(address) || conflicting_url_with_alias(root, address, same_page) {
        return ArticleRecord::Conflict;
    }
    article_record(doc, filter, |item, entries| {
        let page = &item["mainEntityOfPage"];
        let addresses = [
            item.get("url"),
            item.get("canonicalUrl"),
            page.get("@id"),
            page.get("url"),
            page.is_string().then_some(page),
        ];
        if name.is_empty()
            || normalize(item["headline"].as_str()?) != name
            || disputed_state(item)
            || addresses
                .into_iter()
                .flatten()
                .any(|v| !v.as_str().is_some_and(same_page))
        {
            return None;
        }
        read(item, entries, addresses.iter().any(Option::is_some))
    })
}

// Only trust a single article matching the page headline. Nested recommendations
// and arbitrary script assignments must never satisfy an empty extraction.
pub(crate) fn structured_body(doc: &Html, title: &str) -> Option<String> {
    let title = normalize(title);
    if title.is_empty() {
        return None;
    }
    let ArticleRecord::Single((headline, body)) = article_record(doc, "articleBody", |item, _| {
        Some((
            normalize(item["headline"].as_str()?),
            item["articleBody"].as_str()?.to_owned(),
        ))
    }) else {
        return None;
    };
    // Flattened JSON-LD can incorporate entire stylesheets from a promotion.
    // Reject the contaminated field and leave the ordinary DOM fallbacks available.
    if body.contains('{') && body.contains('}') && body.contains("@media") && body.contains(':') {
        return None;
    }
    if headline == title {
        return Some(body);
    }
    if headline.is_empty() {
        return None;
    }
    // Display title cleanup may select a different title or strip a site
    // suffix. Require one Open Graph title and exact headline evidence.
    let head = doc
        .root_element()
        .child_elements()
        .find(|e| e.value().name() == "head")?;
    let mut tags = head
        .child_elements()
        .filter(|e| e.value().name() == "meta" && e.attr("property") == Some("og:title"));
    let og = normalize(tags.next()?.attr("content")?);
    if tags.next().is_some() || og.is_empty() {
        return None;
    }
    if headline == og {
        return Some(body);
    }
    let branded = headline
        .strip_prefix(&og)
        .is_some_and(|suffix| suffix.starts_with(" | ") || suffix.starts_with(" - "));
    (branded
        && head.child_elements().any(|e| {
            e.value().name() == "title" && normalize(&e.text().collect::<String>()) == headline
        }))
    .then_some(body)
}

// The headline may itself contain a separator. Remove only a verified
// publisher suffix from both page titles. Read the independent record in
// the head, never text in a hidden copy of the page.
pub(super) fn publisher_suffix_body(doc: &Html, url: &str, title: &str) -> Option<String> {
    if title.is_empty() || url.is_empty() {
        return None;
    }
    let root = doc.root_element();
    let head = root.child_elements().find(|e| e.value().name() == "head")?;
    let social = unique_meta(head, url, "og:title")?;
    let (name, publisher) = [" | ", " - "]
        .into_iter()
        .filter_map(|sep| social.rsplit_once(sep))
        .max_by_key(|(h, _)| h.len())?;
    if publisher.trim().is_empty()
        || title != social
            && !name
                .strip_prefix(title)
                .is_some_and(|s| s.starts_with(" | ") || s.starts_with(" - "))
        || unique_meta(root, url, "og:type")? != "article"
        || unique_meta(head, url, "og:url")? != url
        || unique_meta(root, url, "og:title")? != social
        || unique_meta(root, url, "og:url")? != url
        || !head.child_elements().any(|n| {
            n.value().name() == "link"
                && n.attr("rel") == Some("canonical")
                && n.attr("href") == Some(url)
        })
        || !head.child_elements().any(|n| {
            n.value().name() == "title" && normalize(&n.text().collect::<String>()) == social
        })
        || !super::layout_recovery::Page::new(doc, url).permits_verified_preview()
    {
        return None;
    }
    let mut record = false;
    let mut title_seen = false;
    let disputed = |n| {
        public_copy::conflicting_region(n, url) || super::owner_layout::conflicting_record(n, url)
    };
    for n in root.descendants().filter_map(ElementRef::wrap) {
        match n.value().name() {
            "html" | "head" | "body" => {}
            "main" | "article" | "h1" => {
                // The duplicated page copy may be inert. Its ownership and
                // any contrary publication flags still have to agree.
                if disputed(n)
                    || n.ancestors().filter_map(ElementRef::wrap).any(disputed)
                    || n.value().name() == "h1" && normalize(&n.text().collect::<String>()) != name
                {
                    return None;
                }
                continue;
            }
            "meta" | "link"
                if n.attr("rel") == Some("canonical")
                    || ["name", "property"]
                        .iter()
                        .filter_map(|k| n.attr(k))
                        .any(|v| {
                            ["og:title", "og:url", "og:type"]
                                .iter()
                                .any(|k| v.eq_ignore_ascii_case(k))
                        }) => {}
            "title" => {
                if title_seen {
                    return None;
                }
                title_seen = true;
            }
            "script" if structured_script(n) && n.text().any(|v| v.contains("Article")) => {
                if record || n.parent()?.id() != head.id() {
                    return None;
                }
                record = true;
            }
            _ => continue,
        }
        if super::hidden_control(n) || disputed(n) {
            return None;
        }
    }
    let ArticleRecord::Single(body) =
        matching_article(doc, name, url, "Article", |item, entries, _| {
            if entries.len() != 1 {
                return None;
            }
            same_record_id(item, url)?;
            if item["publisher"]["name"] != publisher
                || item["url"] != url
                || item["mainEntityOfPage"].is_array()
            {
                return None;
            }
            let body = item["articleBody"].as_str()?;
            (!body.contains(['<', '{']) && !super::public_previews::service_prompt(body))
                .then(|| body.to_owned())
        })
    else {
        return None;
    };
    Some(body)
}

// Pixable stores the published post in a single-line JSON assignment.
// Only decode the first matching literal. Never evaluate JavaScript.
pub(crate) fn published_post(doc: &Html) -> Option<String> {
    let json = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|el| active_script(*el))
        .flat_map(|el| el.text())
        .flat_map(str::lines)
        .find_map(|line| {
            line.trim()
                .strip_prefix("preinit.articleData")?
                .trim_start()
                .strip_prefix('=')
        })?
        .trim()
        .strip_suffix(';')?;
    if json.len() > 256 * 1024 {
        return None;
    }
    let mut data: serde_json::Value = serde_json::from_str(json).ok()?;
    if data["status"] != "ok"
        || data["post"]["type"] != "post"
        || data["post"]["status"] != "publish"
    {
        return None;
    }
    match data["post"]["content"].take() {
        serde_json::Value::String(html) => Some(html),
        _ => None,
    }
}

// Read only the current editorial digest, never the page's story cache.
// Require the page and the specific digest to agree on the headline.
pub(crate) fn digest_story(doc: &Html, title: &str) -> Option<String> {
    let mut scripts = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| active_script(*e) && e.attr("id") == Some("fusion-metadata"));
    let script = scripts.next()?.text().next()?;
    if title.is_empty() || scripts.next().is_some() {
        return None;
    }
    let (_, json) = script.split_once("Fusion.globalContent=")?;
    let mut stream = serde_json::Deserializer::from_str(json).into_iter::<serde_json::Value>();
    let root = stream.next()?.ok()?;
    if !json[stream.byte_offset()..].trim_start().starts_with(';')
        || restricted_part(&root)
        || restricted_part(&root["snack"])
        || root["headlines"]["basic"] != title
    {
        return None;
    }
    let digest = &root["snack"];
    let text = match digest["template_type"].as_str()? {
        "DEFAULT"
            if digest["snack_default"]["item"]["title"] == title
                && digest["extras"]["exibirResumo"] == true =>
        {
            normalize(digest["extras"]["data_resume"]["resume"].as_str()?)
        }
        "RANKING" if digest["snack_ranking"]["title"] == title => {
            let items = digest["snack_ranking"]["items"].as_array()?;
            if items.len() < 2 {
                return None;
            }
            let mut lines = Vec::new();
            for item in items {
                let caption = normalize(item["title"].as_str()?);
                let body = normalize(item["description"].as_str()?);
                if caption.is_empty() || body.is_empty() {
                    return None;
                }
                lines.extend([caption, body]);
            }
            lines.join("\n\n")
        }
        _ => return None,
    };
    (!text.contains('<') && !text.is_empty()).then_some(text)
}

// The app shell has a site title only. Bind the current published post
// to the requested path and slug or numeric ID, ignoring related cards.
pub(crate) fn route_post(doc: &Html, url: &str) -> Option<(String, String)> {
    let path = url
        .split_once("://")?
        .1
        .split_once('/')?
        .1
        .split(['?', '#'])
        .next()?;
    let mut mounts = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "div" && e.attr("data-page").is_some());
    let mount = mounts.next()?;
    let raw = mount.attr("data-page")?;
    if raw.len() > 1024 * 1024
        || mounts.next().is_some()
        || mount.child_elements().next().is_some()
        || std::iter::once(*mount)
            .chain(mount.ancestors())
            .filter_map(ElementRef::wrap)
            .any(|e| super::hidden(e, true, &Default::default(), false, false))
    {
        return None;
    }
    let data: serde_json::Value = serde_json::from_str(raw).ok()?;
    let props = &data["props"];
    let component = data["component"].as_str()?;
    let post = match component {
        "Article/Show" if props.get("post").is_none() => {
            let article = &props["article"];
            let root = doc.root_element();
            let slug = article["slug"].as_str()?;
            let headline = article["meta_title"].as_str()?;
            let og = super::open_graph(root, "og:title")?;
            if slug.is_empty()
                || path.rsplit('/').next()? != slug
                || conflicting_url(root, url)
                || super::open_graph(root, "og:url")? != url
                || super::open_graph(root, "og:type")? != "article"
                || headline.trim().is_empty()
                || (og != headline && !og.strip_prefix(headline)?.starts_with(" — "))
                || article["body_format"] != "html"
                || !article["deleted_at"].is_null()
                || article
                    .get("is_sponsored")
                    .is_some_and(|v| v != false && v != 0)
            {
                return None;
            }
            article
        }
        "Frontend/News/Show" if props["post"]["slug"] == path => &props["post"],
        "details" if props.get("post").is_none() => {
            let article = &props["article"];
            let root = doc.root_element();
            let description =
                super::open_graph(root, "og:description")?.trim_end_matches(['.', '…']);
            if conflicting_url(root, url)
                || article["id"].as_u64()?.to_string() != path.rsplit('/').next()?
                || super::open_graph(root, "og:url")? != url
                || super::open_graph(root, "og:type")? != "article"
                || super::open_graph(root, "og:title")? != article["title"].as_str()?
                || description.chars().nth(39).is_none()
                || !article["content"]
                    .as_str()?
                    .strip_prefix("<p>")?
                    .starts_with(description)
            {
                return None;
            }
            article
        }
        _ => return None,
    };
    if data["url"].as_str()?.strip_prefix('/')? != path
        || post
            .get("url")
            .is_some_and(|v| v != url && v != &data["url"])
        || path.is_empty()
        || post["status"] != "published"
        || restricted_part(&data)
        || restricted_part(&data["props"])
        || restricted_part(post)
        || super::recovery_locked(doc, raw)
        || super::embedded_restricted(doc, raw)
    {
        return None;
    }
    let title = normalize(post["title"].as_str()?);
    if title.is_empty() {
        return None;
    }
    // Never substitute the raw editor draft for the publisher's rendered HTML.
    let field = if component == "Article/Show" {
        "safe_body"
    } else {
        "content"
    };
    Some((title, post[field].as_str()?.to_owned()))
}

mod expanded;
pub(crate) use expanded::expanded_sections;
mod linked_story;
mod public_copy;
pub(crate) use public_copy::{
    conflicting_attributes, conflicting_labels, conflicting_region, lead as verified_lead,
    structured_script, unique_meta,
};
mod public_template;
pub(crate) use public_template::{default_story, lazy_report, template_text};

// A headline panel or just the middle of the story may render first.
// Preserve a visible report in full, even a short correction under its heading.
pub(super) fn complete_report(
    doc: &Html,
    html: &str,
    url: &str,
    article: &crate::Article,
) -> Option<String> {
    let root = doc.root_element();
    let lead = super::open_graph(root, "og:description")?;
    if lead.chars().nth(39).is_none() || article.text.contains(lead) {
        return None;
    }
    let (body, _) = flight_article(doc, html, url, false)?;
    let text = super::public_body(&body, &article.language);
    if !text.starts_with(lead) {
        return None;
    }
    let short_lines = article
        .text
        .lines()
        .all(|line| line.chars().nth(130).is_none());
    let headlines = short_lines
        && !root.descendent_elements().any(|h| {
            h.value().name() == "h1"
                && super::headline_article(h).is_some()
                && super::visible_heading(h, &Default::default()) == article.title
        });
    (headlines || normalize(&text).contains(&normalize(&article.text))).then_some(text)
}

fn alignment(name: &str, value: &str) -> bool {
    let Some((key, align)) = value.trim().trim_end_matches(';').split_once(':') else {
        return false;
    };
    name == "style"
        && key.trim() == "text-align"
        && matches!(
            align.trim(),
            "justify" | "left" | "right" | "center" | "start" | "end"
        )
}

// Alignment and ordinary emphasis don't change the identity of a paragraph.
// Check the visible lead and leave line breaks to the normal HTML extractor.
fn matching_opening(body: &str, lead: &str) -> bool {
    if body
        .strip_prefix("<p>")
        .is_some_and(|s| s.starts_with(lead))
    {
        return true;
    }
    let fragment = Html::parse_fragment(body);
    let root = fragment.root_element();
    let Some(first) = root.child_elements().next() else {
        return false;
    };
    first.value().name() == "p"
        && first.text().collect::<String>().starts_with(lead)
        && root
            .descendent_elements()
            .skip(1)
            .all(|e| match e.value().name() {
                "p" => e
                    .value()
                    .attrs()
                    .all(|(name, value)| alignment(name, value)),
                "strong" | "em" | "b" | "i" | "br" => e.value().attrs().next().is_none(),
                _ => false,
            })
}

// React Flight sends either inline HTML or a byte-counted T record, which
// can span several script tags. Read only a unique published article bound
// to both the current route parameter and the page headline.
pub(crate) fn flight_article(
    doc: &Html,
    html: &str,
    url: &str,
    empty_body: bool,
) -> Option<(String, Option<String>)> {
    if !(html.contains("articleInfo")
        || html.contains("n_details")
        || html.contains("initialArticleResponse"))
        || !html.contains("self.__next_f.push([1,")
        || html.len() > 2 * 1024 * 1024
    {
        return None;
    }
    let title = normalize(super::open_graph(doc.root_element(), "og:title")?);
    let mut wire = String::new();
    let mut ambiguous = false;
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| active_script(*e) && e.attr("type").is_none())
    {
        if let Some(chunk) = e
            .text()
            .next()
            .and_then(|s| s.trim().strip_prefix("self.__next_f.push([1,"))
        {
            ambiguous |= public_copy::conflicting_region(e, url);
            wire.push_str(&serde_json::from_str::<String>(chunk.strip_suffix("])")?).ok()?);
        }
    }
    if super::RESTRICTED.is_match(&wire)
        || super::recovery_locked(doc, &wire)
        || super::embedded_restricted(doc, &wire)
    {
        return None;
    }
    let mut records = std::collections::HashMap::new();
    let mut ids = std::collections::HashSet::new();
    let mut publication = None;
    let mut news_record = false;
    let mut rest = wire.as_str();
    let mut story = None;
    while !rest.is_empty() {
        let (id, row) = rest.split_once(':')?;
        // React Flight stylesheet preload hints have no record ID. Parse
        // only their literal tuple, never request any referenced resource.
        if let Some(hint) = row.strip_prefix("HL").filter(|_| id.is_empty()) {
            let (line, next) = hint.split_once('\n')?;
            let (_, kind): (String, String) = serde_json::from_str(line).ok()?;
            if kind != "style" {
                return None;
            }
            rest = next;
            continue;
        }
        if id.is_empty() || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        // A stream can reuse its ID for open/close frames. The ordinary
        // data records identifying this article must be unambiguous.
        if !row.starts_with("X\n") && !row.starts_with("C\n") && !ids.insert(id) {
            ambiguous = true;
        }
        if let Some(raw) = row.strip_prefix('T') {
            let (size, s) = raw.split_once(',')?;
            let (body, next) = s.split_at_checked(usize::from_str_radix(size, 16).ok()?)?;
            if records.insert(id, body).is_some() {
                return None;
            }
            rest = next;
            continue;
        }
        let (line, next) = row.split_once('\n')?;
        rest = next;
        // Lowercase JSON literals are limited to true, false and null.
        // Only ordinary JSON or typed Flight frames may corroborate bare text.
        if line.as_bytes().first().is_none_or(u8::is_ascii_lowercase)
            && !matches!(line, "null" | "true" | "false")
        {
            ambiguous = true;
        }
        // Traverse component children only, never arbitrary recommendations.
        let linked = line.contains("initialArticleResponse");
        if (line.contains("newsData") && line.contains("n_details")) || linked {
            let root: serde_json::Value = serde_json::from_str(line).ok()?;
            let mut pending = vec![(&root, false)];
            while let Some((node, wrapped)) = pending.pop() {
                let Some(parts) = node.as_array() else {
                    continue;
                };
                if parts.first().and_then(|v| v.as_str()) != Some("$") {
                    pending.extend(parts.iter().map(|part| (part, wrapped)));
                    continue;
                }
                let props = &node[3];
                if disputed_state(props) {
                    return None;
                }
                // Bare text must be reached through neutral component
                // wrappers. An ancestor can carry its own access policy.
                let panel = wrapped
                    || props.as_object().is_some_and(|obj| {
                        obj.keys()
                            .any(|k| !matches!(k.as_str(), "children" | "fallback"))
                    });
                pending.push((&props["children"], panel));
                if props.get("initialArticleResponse").is_some() {
                    let raw = linked_story::verified_body(doc, props, url, &title)?;
                    // Small stories can be inline instead of a separate Flight record.
                    let body = match raw.strip_prefix('$') {
                        Some(key) => *records.get(key)?,
                        None => raw,
                    };
                    let paragraphs = body.contains("<p>")
                        && (raw.starts_with('$') || raw.trim_start().starts_with("<p>"));

                    if story.is_some()
                        || super::RESTRICTED.is_match(body)
                        || (!paragraphs
                            && (!empty_body
                                || wrapped
                                || node[1].as_str().is_none_or(|s| !s.starts_with('$'))
                                || !linked_story::line_break_body(doc, props, body, url, &title)))
                    {
                        return None;
                    }
                    if !paragraphs {
                        publication = Some(
                            props["initialArticleResponse"]["publishedAt"]
                                .as_str()?
                                .to_owned(),
                        );
                    }
                    story = Some(body.to_owned());
                }
                let data = &props["newsData"];
                if data["n_head"] != title {
                    continue;
                }
                let id = data["n_id"].as_u64()?;
                if story.is_some()
                    || title.is_empty()
                    || id == 0
                    || url.rsplit_once('/')?.1 != id.to_string()
                    || super::open_graph(doc.root_element(), "og:url")? != url
                    || conflicting_url(doc.root_element(), url)
                    || data.get("url").is_some_and(|v| v != url)
                    || data["n_status"] != 3
                    || !data["deleted_at"].is_null()
                    || disputed_state(data)
                {
                    return None;
                }
                let key = data["n_details"].as_str()?.strip_prefix('$')?;
                let raw = records.get(key)?;
                if !raw.starts_with("&lt;p") || raw.contains('<') {
                    return None;
                }
                let body = Html::parse_fragment(raw)
                    .root_element()
                    .text()
                    .collect::<String>();
                let lead = super::open_graph(doc.root_element(), "og:description")?;
                if lead.chars().count() < 40 || !matching_opening(&body, lead) {
                    return None;
                }
                news_record = true;
                story = Some(body);
            }
        }
        if !line.contains("articleInfo") {
            continue;
        }
        let values: serde_json::Value = serde_json::from_str(line).ok()?;
        for node in values.as_array()? {
            let props = &node[3];
            if props.get("articleInfo").is_none() {
                continue;
            }
            let data = &props["articleInfo"]["data"];
            let headline = normalize(data["title"].as_str()?);
            let code = props["article_code"].as_str()?;
            if story.is_some()
                || node[0] != "$"
                || code.is_empty()
                || data["code"] != code
                || data["status"] != "published"
                || data.get("url").is_some_and(|v| url.is_empty() || v != url)
                || restricted_part(props)
                || restricted_part(&props["articleInfo"])
                || restricted_part(data)
                || headline.is_empty()
                || !title.strip_prefix(&headline).is_some_and(|tail| {
                    tail.is_empty() || tail.trim_start().starts_with(['|', '｜'])
                })
            {
                return None;
            }
            let content = data["content"].as_str()?;
            let body = match content.strip_prefix('$') {
                Some(key) => *records.get(key)?,
                None => content,
            };
            if !body.contains("<p>")
                || super::RESTRICTED.is_match(body)
                || super::recovery_locked(&Html::parse_document(body), body)
            {
                return None;
            }
            story = Some(body.to_owned());
        }
    }
    if (publication.is_some() || news_record)
        && (ambiguous
            || !html
                .rsplit_once("self.__next_f.push([1,")?
                .1
                .contains("</script>"))
    {
        return None;
    }
    Some((story?, publication))
}

// Server-rendered components may supply the article as a JSON property.
// Reject sibling recommendations, drafts and data for any other route.
pub(crate) fn component_body(doc: &Html, url: &str, title: &str) -> Option<String> {
    if url.is_empty() || title.is_empty() {
        return None;
    }
    let mut nodes = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "article-component" && e.attr(":article").is_some());
    let e = nodes.next()?;
    if nodes.next().is_some()
        || std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .any(|n| {
                matches!(n.value().name(), "aside" | "footer")
                    || super::hidden(n, true, &Default::default(), false, false)
            })
    {
        return None;
    }
    let json = e.attr(":article")?;
    if json.len() > 1024 * 1024
        || super::recovery_locked(doc, json)
        || super::embedded_restricted(doc, json)
    {
        return None;
    }
    let data: serde_json::Value = serde_json::from_str(json).ok()?;
    if data["url"] != url
        || data["title"] != title
        || data["sponsored"] != 0
        || data["status"] != 1
        || restricted_part(&data)
    {
        return None;
    }
    Some(data["body"].as_str()?.to_owned())
}

// Some script-rendered stories publish a plain microdata field between
// the head metadata and the canonical link. Do not search arbitrary
// hidden DOM subtrees, or treat quoted markup as executable HTML.
pub(crate) fn microdata_body(doc: &Html, html: &str, title: &str, url: &str) -> Option<String> {
    let root = doc.root_element();
    if title.is_empty()
        || url.is_empty()
        || super::open_graph(root, "og:type")? != "article"
        || super::open_graph(root, "og:url")? != url
        || super::open_graph(root, "og:title")? != title
    {
        return None;
    }
    // Leave ambiguous access declarations for a caller retry. This field
    // has no enclosing visible article on which to check access controls.
    static AMBIGUOUS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            "(?i)isAccessibleForFree|paywall|premium|subscriber|subscription|sponsored|locked",
        )
        .unwrap()
    });
    if AMBIGUOUS.is_match(html) {
        return None;
    }
    if conflicting_url(root, url) {
        return None;
    }
    let lead = super::open_graph(root, "og:description")?.trim_end_matches(['.', '…']);
    lead.chars().nth(59)?;
    let mut items = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.attr("itemprop") == Some("articleBody"));
    let e = items.next()?;
    if items.next().is_some()
        || e.value().name() != "div"
        || !e.attr("style").is_some_and(super::inline_display_none)
        || e.value()
            .attrs()
            .any(|(key, _)| !matches!(key, "style" | "itemprop"))
        || e.parent().and_then(ElementRef::wrap)?.value().name() != "body"
        || e.prev_siblings().any(|n| ElementRef::wrap(n).is_some())
        || e.child_elements().next().is_some()
        || !e
            .next_siblings()
            .filter_map(ElementRef::wrap)
            .take(4)
            .any(|n| {
                n.value().name() == "link"
                    && n.attr("rel") == Some("canonical")
                    && n.attr("href") == Some(url)
            })
    {
        return None;
    }
    let raw = e.text().next()?.trim();
    if raw.len() > 256 * 1024
        || raw.contains('<')
        || !raw.starts_with(lead)
        || raw.len() <= lead.len()
    {
        return None;
    }
    let text = normalize(
        &raw.replace("&quot;", "\"")
            .replace("&amp;nbsp;", " ")
            .replace("&nbsp;", " ")
            .replace("&amp;", "&"),
    );
    Some(text)
}

// Canonical permalinks can add a path slash. Never trim a query value.
pub(super) fn permalink<'a>(url: &'a str, declared: Option<&'a str>) -> &'a str {
    declared
        .filter(|og| {
            !url.is_empty()
                && !url.contains(['?', '#'])
                && (og.strip_suffix('/') == Some(url) || url.strip_suffix('/') == Some(*og))
        })
        .unwrap_or(url)
}

pub(super) fn conflicting_url(root: ElementRef, url: &str) -> bool {
    conflicting_url_with_alias(root, url, |_| false)
}

pub(super) fn conflicting_url_with_alias(
    root: ElementRef,
    url: &str,
    canonical_alias: impl Fn(&str) -> bool,
) -> bool {
    let base = std::cell::LazyCell::new(|| {
        if root
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|e| e.value().name() == "base" && e.attr("href").is_some())
        {
            return None;
        }
        url::Url::parse(url).ok()
    });
    // Multiple publishers repeat a canonical link. Every declaration
    // must identify the same page, even those outside the head.
    root.descendants()
        .filter_map(ElementRef::wrap)
        .any(|e| match e.value().name() {
            "meta" if e.attr("property") == Some("og:url") => e.attr("content") != Some(url),
            "link"
                if e.attr("rel").is_some_and(|rels| {
                    rels.split_ascii_whitespace()
                        .any(|r| r.eq_ignore_ascii_case("canonical"))
                }) =>
            {
                e.attr("href").is_none_or(|href| {
                    href != url
                        && !canonical_alias(href)
                        && !(href.starts_with('/')
                            && !href.starts_with("//")
                            && base
                                .as_ref()
                                .is_some_and(|u| u.join(href).is_ok_and(|resolved| resolved == *u)))
                })
            }
            _ => false,
        })
}

// Some pages defer showing even a public body until their access script runs.
// Require an explicit free declaration for this URL, a matching visible headline
// and lead, and a single dedicated free region. Never render arbitrary hidden HTML.
pub(crate) fn free_continuation(doc: &Html, html: &str, url: &str, lead: &str) -> Option<String> {
    use super::{access_marker, hidden, open_graph, visible_heading, RESTRICTED};
    let root = doc.root_element();
    if url.is_empty()
        || lead.is_empty()
        || open_graph(root, "og:description")? != lead
        || open_graph(root, "og:url")? != url
        || conflicting_url(root, url)
    {
        return None;
    }
    let nodes = || root.descendants().filter_map(ElementRef::wrap);
    let mut blocks = nodes().filter(|e| e.attr("id") == Some("articleFree"));
    let block = blocks.next()?;
    let empty = Default::default();
    if blocks.next().is_some()
        || block.value().name() != "div"
        || block.attr("style")?.trim() != "display: none;"
        || block
            .value()
            .attrs()
            .any(|(k, _)| !matches!(k, "id" | "class" | "style"))
        || block
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|e| hidden(e, true, &empty, false, false))
        || nodes().any(|e| {
            // Only unrelated recommendation headings and empty banner links
            // can carry access-themed styling outside this article.
            e.attr("id") == Some("articleLock")
                || super::explicit_denial(e)
                || (access_marker(e)
                    && !(e.value().name() == "h3"
                        && super::named(e, "image-locked")
                        && e.ancestors()
                            .filter_map(ElementRef::wrap)
                            .any(|a| a.value().name() == "article" && super::named(a, "card"))))
                || (super::id_or_class(e).any(|v| RESTRICTED.is_match(v))
                    && !(e.value().name() == "section"
                        && e.attr("style").is_some_and(super::inline_display_none)
                        && e.text().all(|t| t.trim().is_empty())))
        })
        || !nodes().any(|e| e.value().name() == "link" && e.attr("rel") == Some("canonical"))
        || block
            .ancestors()
            .chain(block.descendants())
            .filter_map(ElementRef::wrap)
            .any(|e| access_marker(e) || super::id_or_class(e).any(|v| RESTRICTED.is_match(v)))
        || super::access_denied(html)
        || super::LOCKED.is_match(html)
    {
        return None;
    }
    let mut scripts = nodes().filter(|e| {
        active_script(*e)
            && e.attr("type")
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/ld+json"))
    });
    let raw = scripts.next()?.text().next()?;
    if scripts.next().is_some() || raw.len() > 256 * 1024 {
        return None;
    }
    let data: serde_json::Value = serde_json::from_str(raw).ok()?;
    let mut articles = data["@graph"]
        .as_array()?
        .iter()
        .filter(|v| matches!(v["@type"].as_str(), Some("Article" | "NewsArticle")));
    let item = articles.next()?;
    let mut headings = nodes().filter(|e| e.value().name() == "h1");
    let heading = headings.next()?;
    if articles.next().is_some()
        || headings.next().is_some()
        || restricted_part(item)
        || item["headline"].as_str()?.trim().is_empty()
        || std::iter::once(heading)
            .chain(heading.ancestors().filter_map(ElementRef::wrap))
            .any(|e| {
                hidden(e, true, &empty, false, false)
                    || access_marker(e)
                    || super::id_or_class(e).any(|v| RESTRICTED.is_match(v))
            })
        || item["isAccessibleForFree"] != true
        || item["mainEntityOfPage"] != url
        || item["description"] != lead
        || item["headline"].as_str()?.replace("&#34;", "\"") != visible_heading(heading, &empty)
        || !heading
            .ancestors()
            .any(|n| Some(n.id()) == block.parent().map(|p| p.id()))
    {
        return None;
    }
    let mut body = vec![lead.to_owned()];
    if let Some(header) = heading
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "header")
    {
        for caption in header
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| {
                e.value().name() == "p" && e.value().classes().any(|c| c.ends_with("__caption"))
            })
        {
            if caption.value().attrs().all(|(k, _)| k == "class")
                && caption
                    .value()
                    .classes()
                    .all(|v| v.ends_with("__caption") || v == "border-m-none")
                && caption.child_elements().next().is_none()
                && caption
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .all(|e| !hidden(e, true, &empty, false, false))
            {
                let text = visible_heading(caption, &empty);
                if !text.is_empty() && text != lead {
                    body.push(text);
                }
            }
        }
    }
    let intro_count = body.len();
    for child in block.child_elements().filter(|e| {
        matches!(e.value().name(), "p" | "h2") && !hidden(*e, true, &empty, false, false)
    }) {
        let text = visible_heading(child, &empty);
        if !text.is_empty() && text != lead {
            body.push(text);
        }
    }
    (body.len() >= intro_count + 2).then(|| body.join("\n\n"))
}

// All Next.js routes require one unambiguous inline state. Check uniqueness
// before trusting the MIME type, even if only one candidate is valid JSON.
pub(super) fn next_data(root: ElementRef) -> Option<serde_json::Value> {
    let mut scripts = root
        .descendent_elements()
        .filter(|e| active_script(*e) && e.attr("id") == Some("__NEXT_DATA__"));
    let script = scripts.next()?;
    let raw = script.text().next()?;
    if scripts.next().is_some()
        || script.attr("type") != Some("application/json")
        || raw.len() > 1024 * 1024
    {
        return None;
    }
    serde_json::from_str(raw).ok()
}

// Pages Router can defer the post body until hydration. Never search
// related posts or accept a stale fallback page for a different route.
pub(crate) fn next_post(doc: &Html, url: &str, language: &str) -> Option<String> {
    let root = doc.root_element();
    let canonical = super::open_graph(root, "og:url")?;
    let slug = canonical
        .trim_end_matches('/')
        .split_once("://")?
        .1
        .split_once('/')?
        .1;
    let lead = super::open_graph(root, "og:description")?.trim_end_matches(['.', '…']);
    if slug.is_empty()
        || slug.contains(['/', '?', '#'])
        || canonical.trim_end_matches('/') != url.trim_end_matches('/')
        || conflicting_url(root, canonical)
        || super::open_graph(root, "og:type")? != "article"
        || lead.chars().nth(39).is_none()
    {
        return None;
    }
    let data = next_data(root)?;
    let props = &data["props"]["pageProps"];
    let post = &props["post"];
    let title = super::open_graph(root, "og:title")?;
    let mut headings = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "h1");
    let heading = headings.next()?;
    if data["page"] != "/[slug]"
        || data["isFallback"] != false
        || data["query"]["slug"] != slug
        || post["slug"] != slug
        || post["__typename"] != "Post"
        || post["status"] != "publish"
        || post["title"] != title
        || title.trim().is_empty()
        || post.get("url").is_some_and(|url| url != canonical)
        || [&data, &data["props"], props, post]
            .into_iter()
            .any(restricted_part)
        || headings.next().is_some()
        || std::iter::once(heading)
            .chain(heading.ancestors().filter_map(ElementRef::wrap))
            .any(|e| super::hidden(e, true, &Default::default(), false, false))
        || super::visible_heading(heading, &Default::default()) != title
    {
        return None;
    }
    let content = post["content"].as_str()?;
    let mut text = super::public_body(content, language);
    // Keep quotations and inline sources. A cross-story prompt must
    // consist entirely of the label and the headline of one link.
    if text.contains("BACA JUGA:") {
        let fragment = Html::parse_fragment(content);
        let mut prompts = std::collections::HashSet::new();
        for p in fragment
            .root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| e.value().name() == "p")
        {
            let Some(link) = p
                .descendants()
                .filter_map(ElementRef::wrap)
                .find(|e| e.value().name() == "a" && e.attr("href").is_some())
            else {
                continue;
            };
            let headline = normalize(&link.text().collect::<String>());
            let line = normalize(&p.text().collect::<String>());
            if !headline.is_empty() && line.strip_prefix("BACA JUGA: ") == Some(&headline) {
                prompts.insert(line);
            }
        }
        text = text
            .split("\n\n")
            .filter(|line| !prompts.contains(*line))
            .collect::<Vec<_>>()
            .join("\n\n");
    }
    text.starts_with(lead).then_some(text)
}

// A page-wide membership label is not enough to disqualify visible prose.
// Check explicit restrictions and publication state on the document and
// its components. JSON nesting is bounded by serde_json's recursion limit.
pub(super) fn disputed_state(v: &serde_json::Value) -> bool {
    disputed_state_with(v, &[])
}

// A membership label can coexist with a verified public article. Only
// use it as a veto where metadata is needed to identify ambiguous copy.
pub(super) fn disputed_state_with(v: &serde_json::Value, extra_flags: &[&str]) -> bool {
    if let Some(items) = v.as_array() {
        return items
            .iter()
            .any(|item| disputed_state_with(item, extra_flags));
    }
    unpublished_or_restricted(v)
        || v.get("isPublic").is_some_and(|x| x != true)
        || !v["deletedAt"].is_null()
        || ["requiresLogin", "isRestricted", "isDeleted"]
            .iter()
            .chain(extra_flags)
            .any(|k| v.get(*k).is_some_and(|x| x != false))
        || v.get("status")
            .is_some_and(|x| x != "published" && x != "publish")
        || ["@graph", "mainEntity", "mainEntityOfPage", "hasPart"]
            .iter()
            .any(|k| {
                v.get(*k)
                    .is_some_and(|item| disputed_state_with(item, extra_flags))
            })
}

pub(super) fn disputed_publication(root: ElementRef, url: &str) -> bool {
    disputed_publication_with(root, url, &[])
}

pub(super) fn disputed_publication_with(root: ElementRef, url: &str, extra_flags: &[&str]) -> bool {
    root.descendent_elements()
        .filter(|n| public_copy::structured_script(*n))
        .any(|script| {
            if crate::hidden_control(script) || conflicting_region(script, url) {
                return true;
            }
            let Some(raw) = script.text().next().filter(|s| s.len() <= 262144) else {
                return true;
            };
            let Ok(data) = serde_json::from_str::<serde_json::Value>(raw) else {
                return true;
            };
            disputed_state_with(&data, extra_flags)
        })
}

pub(super) fn unpublished_or_restricted(item: &serde_json::Value) -> bool {
    restricted_part(item)
        || ["isPro", "requiresRegistration"]
            .iter()
            .any(|key| item.get(*key).is_some_and(|v| v != false))
        || item.get("isPublished").is_some_and(|v| v != true)
        || [
            "isPreview",
            "preview",
            "isDraft",
            "draft",
            "isPrivate",
            "private",
            "paywall",
        ]
        .iter()
        .any(|k| item.get(*k).is_some_and(|v| v != false && !v.is_null()))
        || ["access", "accessLevel", "visibility"]
            .iter()
            .any(|k| item.get(*k).is_some_and(|v| v != "public" && v != "free"))
}

// Some pages render only a related event while the article is in the
// route data. Account for the entire selection before replacing it.
pub(super) fn article_over_event(
    doc: &Html,
    url: &str,
    article: &crate::Article,
) -> Option<String> {
    let root = doc.root_element();
    let slug = url
        .split_once("://")?
        .1
        .split_once('/')?
        .1
        .strip_prefix("articles/")?;
    if slug.is_empty()
        || slug.contains(['/', '?', '#'])
        || super::open_graph(root, "og:url")? != url
        || conflicting_url(root, url)
    {
        return None;
    }
    let data = next_data(root)?;
    let props = &data["props"]["pageProps"];
    let story = &props["article"];
    let title = story["title"].as_str()?.trim();
    let lead = super::open_graph(root, "og:description")?.trim();
    if data["page"] != "/articles/[slug]"
        || data["isFallback"] != false
        || data["query"]["slug"] != slug
        || story["slug"] != slug
        || story["publishedAt"].as_str()?.trim().is_empty()
        || story
            .get("status")
            .is_some_and(|s| s != "published" && s != "publish")
        || story.get("url").is_some_and(|v| v != url)
        || [&data, &data["props"], props, story]
            .into_iter()
            .any(unpublished_or_restricted)
        || title.is_empty()
        || title != article.title
        || super::open_graph(root, "og:title")?
            .split('|')
            .next()?
            .trim()
            != title
        || lead.chars().nth(39).is_none()
        || !story["summary"].as_str()?.starts_with(lead)
        || !story["relatedEvents"].as_array()?.iter().any(|event| {
            event["description"].as_str().is_some_and(|desc| {
                desc.trim().chars().nth(39).is_some()
                    && article
                        .text
                        .strip_prefix(desc.trim())
                        .is_some_and(|tail| matches!(tail.trim(), "" | "View More"))
            })
        })
    {
        return None;
    }
    let body = super::public_body(story["body"].as_str()?, &article.language);
    (body.starts_with(lead) && body.contains("\n\n")).then_some(body)
}
