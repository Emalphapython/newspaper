//! A press release may put its entire public copy in the NewsArticle
//! description. Inert markup can supply paragraph and table boundaries
//! only when it accounts for exactly that copy, with the same headline.
use crate::{embedded, normalize};
use scraper::{ElementRef, Html};

fn lines(table: ElementRef) -> Option<String> {
    let mut rows = Vec::new();
    for row in table
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "tr")
    {
        let values = row
            .child_elements()
            .map(|cell| {
                matches!(cell.value().name(), "th" | "td")
                    .then(|| normalize(&cell.text().collect::<String>()))
            })
            .collect::<Option<Vec<_>>>()?;
        if values.is_empty() {
            return None;
        }
        rows.push(values.join(" | "));
    }
    (!rows.is_empty()).then(|| rows.join("\n"))
}

pub(crate) fn template_text(doc: &Html, url: &str) -> Option<(String, String)> {
    let root = doc.root_element();
    let nodes = || root.descendants().filter_map(ElementRef::wrap);
    let mut scripts = nodes().filter(|e| super::public_copy::structured_script(*e));
    let script = scripts.next()?;
    if !script
        .parent()
        .and_then(ElementRef::wrap)
        .is_some_and(|p| p.value().name() == "head")
        || super::public_copy::conflicting_region(script, url)
        || scripts.next().is_some()
    {
        return None;
    }
    let raw = script.text().next()?;
    if raw.len() > 262144 {
        return None;
    }
    let data: serde_json::Value = serde_json::from_str(raw).ok()?;
    let title = data["headline"].as_str()?;
    let lead = super::public_copy::lead(doc, url, title, &data)?;
    let lead = lead.trim_end_matches(['.', '…', ' ']);
    lead.chars().nth(39)?;
    let copy = normalize(data["description"].as_str()?);
    let published = data["datePublished"].as_str()?.to_owned();
    if data["@type"] != "NewsArticle"
        || data["url"] != url
        || embedded::unpublished_or_restricted(&data)
        || data.get("status").is_some_and(|v| v != "published")
        || crate::date::resolve("", std::slice::from_ref(&published)).is_none()
        || !copy.starts_with(lead)
        || copy.len() == lead.len()
    {
        return None;
    }
    let unavailable = |e: ElementRef| {
        crate::excluded_photo(e)
            || super::public_copy::conflicting_region(e, url)
            || matches!(e.value().name(), "style" | "script" | "svg")
    };

    let mut headings = nodes()
        .filter(|e| matches!(e.value().name(), "h1" | "h2" | "h3"))
        .filter(|e| {
            !e.ancestors()
                .filter_map(ElementRef::wrap)
                .any(|p| crate::hidden_control(p) || crate::named(p, "hidden"))
        });
    let heading = headings.next()?;
    if headings.next().is_some()
        || heading
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(unavailable)
        || heading
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(unavailable)
        || normalize(&heading.text().collect::<String>()) != title
    {
        return None;
    }
    let template = heading
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "template")?;
    let mut groups = template
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| {
            matches!(e.value().name(), "span" | "div" | "section" | "article")
                && e.child_elements()
                    .filter(|p| p.value().name() == "p")
                    .nth(1)
                    .is_some()
        });
    let group = groups.next()?;
    let owner = |e: ElementRef| {
        std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .find(|ancestor| ancestor.value().name() == "article")
            .map(|n| n.id())
    };
    let nearest = group
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "template")?;
    if nearest != template
        || template
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|e| e.value().name() == "template")
        || owner(heading) != owner(group)
        || groups.next().is_some()
        || group
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(unavailable)
        || group
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|e| unavailable(e) || e.value().name() == "template")
        || normalize(&group.text().collect::<String>()) != copy
    {
        return None;
    }
    let mut blocks = Vec::new();
    for block in group.child_elements() {
        blocks.push(match block.value().name() {
            "p" => normalize(&block.text().collect::<String>()),
            "table"
                if !block
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|e| e != block && e.value().name() == "table") =>
            {
                lines(block)?
            }
            _ => return None,
        });
    }
    let text = blocks.join("\n\n");
    (normalize(&text.replace(" | ", " ")) == copy).then_some((text, published))
}
