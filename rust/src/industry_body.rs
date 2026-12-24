use super::{
    access_marker, hidden_control, hidden_layout, id_or_class, normalize, ElementRef, Html, NOISE,
    RESTRICTED,
};
use scraper::Selector;

// A loading snapshot can paint an article before hydration while keeping
// duplicate content out of the accessibility tree. Only trust the summary
// in a full-screen snapshot, never the surrounding cards or loading script.
pub(super) fn snapshot(doc: &Html) -> Option<String> {
    let selector = Selector::parse(
        r#"body > div[id$="-snap"][aria-hidden="true"] > article > header:has(> h1) + aside > p.lead"#,
    ).ok()?;
    let mut candidates = doc.select(&selector);
    let lead = candidates.next()?;
    if candidates.next().is_some() || lead.child_elements().next().is_some() {
        return None;
    }
    let heading_selector = Selector::parse("h1").ok()?;
    let mut headings = doc.select(&heading_selector);
    let heading = headings.next()?;
    if headings.next().is_some() || normalize(&heading.text().collect::<String>()).is_empty() {
        return None;
    }
    let snapshot = lead.ancestors().filter_map(ElementRef::wrap).nth(2)?;
    let style = snapshot.attr("style")?;
    if ![
        "position:absolute",
        "top:0",
        "left:0",
        "right:0",
        "min-height:100vh",
    ]
    .iter()
    .all(|required| style.split(';').any(|s| s.trim() == *required))
    {
        return None;
    }
    if lead
        .ancestors()
        .filter_map(ElementRef::wrap)
        .chain([lead, heading, heading.parent().and_then(ElementRef::wrap)?])
        .any(|e| {
            access_marker(e)
                || id_or_class(e).any(|s| RESTRICTED.is_match(s) || NOISE.is_match(s))
                || if e == snapshot {
                    hidden_layout(e)
                } else {
                    hidden_control(e)
                }
        })
    {
        return None;
    }
    let text = normalize(&lead.text().collect::<String>());
    if text.chars().count() < 80 {
        return None;
    }
    let mut result = text.clone();
    if let Some(list) = lead
        .next_siblings()
        .find_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "ul" && public_metric(*e))
    {
        // Summary lists often repeat the headline figures. Retain only
        // additional measurements, never linked stories or hidden offers.
        let numbers: Vec<_> = text.split(|c: char| !c.is_numeric()).collect();
        for item in list.child_elements().take(10) {
            if item.value().name() != "li"
                || !public_metric(item)
                || !item
                    .descendants()
                    .filter(|n| n.id() != item.id())
                    .filter_map(ElementRef::wrap)
                    .all(|e| {
                        matches!(e.value().name(), "span" | "strong" | "b" | "em")
                            && public_metric(e)
                    })
            {
                continue;
            }
            let line = normalize(&item.text().collect::<String>());
            let Some((label, value)) = line.split_once([':', '：']) else {
                continue;
            };
            if !label.trim().is_empty()
                && label.chars().count() <= 50
                && value.chars().count() <= 100
                && value
                    .split(|c: char| !c.is_numeric())
                    .any(|n| !n.is_empty() && !numbers.contains(&n))
                && !result.contains(&line)
            {
                result.push_str("\n\n");
                result.push_str(&line);
            }
        }
    }
    Some(result)
}

fn public_metric(e: ElementRef) -> bool {
    !hidden_control(e)
        && !access_marker(e)
        && !id_or_class(e).any(|s| RESTRICTED.is_match(s) || NOISE.is_match(s))
}
