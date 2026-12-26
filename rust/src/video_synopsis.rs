use super::{embedded, hidden, normalize, open_graph, visible_heading};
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

// Only a self-contained consent widget may be displaced. A privacy link
// inside the story, or a notice followed by reporting, is insufficient.
pub(super) fn consent_only(doc: &Html, text: &str) -> bool {
    if text.len() > 1024
        || text.contains('\n')
        || !(text.starts_with("En ")
            && text.contains("utilizamos")
            && text.contains("cookies")
            && (text.contains("continúa navegando") || text.contains("Al continuar")))
    {
        return false;
    }
    doc.root_element().descendent_elements().any(|p| {
        if p.value().name() != "p"
            || !p.child_elements().any(|a| {
                a.value().name() == "a" && a.attr("href").is_some_and(|h| h.contains("cookie"))
            })
            || normalize(&p.text().collect::<String>()) != text
        {
            return false;
        }
        let Some(panel) = p.parent().and_then(ElementRef::wrap) else {
            return false;
        };
        panel.value().name() == "div"
            && !panel
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|a| matches!(a.value().name(), "article" | "blockquote"))
            && panel.descendent_elements().any(|b| {
                b.value().name() == "button"
                    && !super::hidden_control(b)
                    && matches!(
                        normalize(&b.text().collect::<String>())
                            .to_lowercase()
                            .as_str(),
                        "aceptar" | "entiendo"
                    )
            })
            && super::filtered_text(panel, |e| e.value().name() == "button") == text
    })
}

// A syndicated video can have a different canonical publisher. Require
// the same path and an exact match between visible copy and video data.
pub(super) fn extract(doc: &Html, url: &str) -> Option<(String, Option<String>)> {
    let root = doc.root_element();
    let nodes = || root.descendants().filter_map(ElementRef::wrap);
    let meta = |key| open_graph(root, key);
    let title = meta("og:title")?;
    let desc = meta("og:description")?.trim();
    let path = url
        .trim_end_matches('/')
        .split_once("://")?
        .1
        .split_once('/')?
        .1;
    let nested = !matches!(path.split('/').next()?, "video" | "videos");
    // Outside a dedicated video route require a canonical and the full
    // visible summary. Some CMSs escape their paragraph's inline wrapper.
    let lead = if nested {
        if !nodes().any(|n| {
            n.value().name() == "link"
                && n.attr("rel") == Some("canonical")
                && n.attr("href") == Some(url)
                && !n
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|p| matches!(p.value().name(), "template" | "noscript"))
        }) {
            return None;
        }
        desc.strip_prefix("<span>")
            .and_then(|s| s.strip_suffix("</span>"))
            .unwrap_or(desc)
    } else {
        desc.trim_end_matches(['.', '…', ' '])
    };
    if meta("og:url")?.trim_end_matches('/') != url.trim_end_matches('/')
        || lead.chars().nth(39).is_none()
        || title.trim().is_empty()
        || (nested && embedded::disputed_publication(root))
    {
        return None;
    }
    let mut headings = nodes().filter(|e| e.value().name() == "h1");
    let heading = headings.next()?;
    if headings.next().is_some()
        || !public(heading)
        || (nested
            && std::iter::once(heading)
                .chain(heading.ancestors().filter_map(ElementRef::wrap))
                .any(|h| embedded::conflicting_region(h, url)))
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
        if !embedded::structured_script(e) {
            continue;
        }
        let raw = e.text().next()?;
        if raw.len() > 262144 || (!raw.contains("VideoObject") && !nested) {
            continue;
        }
        let data: serde_json::Value = serde_json::from_str(raw).ok()?;
        if nested && embedded::unpublished_or_restricted(&data) {
            return None;
        }
        for video in data
            .as_array()
            .or_else(|| data["@graph"].as_array())
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(&data))
        {
            if nested && matches!(video["@type"].as_str(), Some("Article" | "NewsArticle")) {
                return None;
            }
            if video["@type"] != "VideoObject" {
                continue;
            }
            if found.is_some() || video["name"] != title || embedded::restricted_part(video) {
                return None;
            }
            let uploaded = video["uploadDate"]
                .as_str()
                .map(String::from)
                .filter(|d| super::date::resolve("", std::slice::from_ref(d)).is_some());
            if nested {
                uploaded.as_ref()?;
                embedded::verified_lead(doc, url, title, video)?;
                if video.get("url").is_some_and(|u| u != url)
                    || std::iter::once(e)
                        .chain(e.ancestors().filter_map(ElementRef::wrap))
                        .any(|n| super::hidden_control(n) || embedded::conflicting_region(n, url))
                {
                    return None;
                }
            }
            found = Some((normalize(video["description"].as_str()?), uploaded));
        }
    }
    let (summary, uploaded) = found?;
    if !summary.starts_with(lead) || (nested && summary != lead) {
        return None;
    }
    nodes()
        .filter(|e| matches!(e.value().name(), "p" | "figcaption"))
        .find(|e| {
            public(*e)
                && (!nested || same_section(heading, *e, title))
                && (!nested
                    || !e
                        .ancestors()
                        .filter_map(ElementRef::wrap)
                        .chain(e.descendent_elements())
                        .any(|n| embedded::conflicting_region(n, url)))
                && super::filtered_text(*e, |child| {
                    super::unrelated_detail(child)
                        || super::restricted_region(child)
                        || hidden(child, true, &Default::default(), false, false)
                }) == summary
        })
        .map(|_| (summary, uploaded))
}

// An unrelated card below the article can repeat the synopsis. Do not
// cross into another story or recover a caption preceding the headline.
fn same_section(heading: ElementRef, caption: ElementRef, title: &str) -> bool {
    let Some(parent) = heading.parent().and_then(ElementRef::wrap) else {
        return false;
    };
    if !matches!(parent.value().name(), "article" | "section" | "main") {
        return false;
    }
    for n in parent
        .descendent_elements()
        .skip_while(|e| *e != heading)
        .skip(1)
    {
        if n == caption {
            return true;
        }
        if matches!(n.value().name(), "article" | "section" | "main")
            || (matches!(n.value().name(), "h2" | "h3")
                && visible_heading(n, &Default::default()) != title)
        {
            return false;
        }
    }
    false
}
