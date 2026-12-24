//! Restore article-local fact panels only when their neighboring prose was selected.
use super::{access_marker, hidden, named, next_element, visible_heading};
use scraper::{ElementRef, Html};
use std::collections::HashSet;

fn blocked(e: ElementRef) -> bool {
    matches!(
        e.value().name(),
        "aside" | "nav" | "footer" | "form" | "a" | "button"
    ) || access_marker(e)
        || hidden(e, true, &HashSet::new(), false, false)
}

fn parent(e: ElementRef<'_>) -> Option<ElementRef<'_>> {
    e.parent().and_then(ElementRef::wrap)
}

fn list(e: ElementRef, text: &mut String) -> Option<()> {
    let (items, body, tag) = if named(e, "c-bullets") {
        let body = next_element(e)?;
        if !named(body, "o-content-from-editor") || !named(e, "o-content-from-editor") {
            return None;
        }
        let ul = e.child_elements().next()?.child_elements().next()?;
        if ul.value().name() != "ul" {
            return None;
        }
        (ul, body, "li")
    } else {
        let title = e
            .ancestors()
            .take(5)
            .filter_map(ElementRef::wrap)
            .find(|a| named(*a, "card-title"))?;
        let body = next_element(title)?.child_elements().next()?;
        if body.attr("id") != Some("paragraph-1") {
            return None;
        }
        (e, body, "p")
    };
    if std::iter::once(e)
        .chain(e.ancestors().filter_map(ElementRef::wrap))
        .any(blocked)
        || e.descendants().filter_map(ElementRef::wrap).any(blocked)
        || std::iter::once(body)
            .chain(body.ancestors().filter_map(ElementRef::wrap))
            .any(blocked)
    {
        return None;
    }
    let mut facts = Vec::new();
    for item in items.child_elements() {
        if item.value().name() != tag || facts.len() >= 10 {
            return None;
        }
        let fact = visible_heading(item, &HashSet::new());
        if !fact.is_empty() {
            facts.push(fact);
        }
    }
    facts
        .iter()
        .filter(|s| s.chars().nth(48).is_some())
        .nth(1)?;
    let opening = body.child_elements().find(|p| p.value().name() == "p")?;
    let start = visible_heading(opening, &HashSet::new());
    if start.len() >= 40 && text.starts_with(&start) {
        facts.retain(|s| !text.contains(s.as_str()));
        if !facts.is_empty() {
            text.insert_str(0, &format!("{}\n\n", facts.join("\n\n")));
        }
    } else if text == &facts.join("\n\n")
        && body.child_elements().all(|p| p.value().name() == "p")
        && !body.descendants().filter_map(ElementRef::wrap).any(blocked)
    {
        for p in body.child_elements() {
            let prose = visible_heading(p, &HashSet::new());
            if !prose.is_empty() {
                text.push_str("\n\n");
                text.push_str(&prose);
            }
        }
    }
    Some(())
}

fn indicator(e: ElementRef, text: &mut String) -> Option<()> {
    let details = parent(e)?;
    let description = next_element(e)?;
    if details.value().name() != "details"
        || description.value().name() != "p"
        || e.child_elements().nth(1).is_none()
        || !e.child_elements().any(|v| v.value().name() == "strong")
        || !e
            .ancestors()
            .take(4)
            .filter_map(ElementRef::wrap)
            .any(|s| s.value().name() == "section" && s.attr("aria-label").is_some())
        || blocked(e)
        || blocked(description)
        || e.ancestors().filter_map(ElementRef::wrap).any(blocked)
        || e.descendants().filter_map(ElementRef::wrap).any(blocked)
    {
        return None;
    }
    let prose = visible_heading(description, &HashSet::new());
    if prose.len() < 30 {
        return None;
    }
    let offset = text.find(&prose)?;
    if offset != 0 && !text[..offset].ends_with("\n\n") {
        return None;
    }
    let raw = visible_heading(e, &HashSet::new());
    // Signs, currencies and units may be direct text between styled values.
    let label = if e
        .children()
        .any(|n| n.value().as_text().is_some_and(|t| !t.trim().is_empty()))
    {
        raw.clone()
    } else {
        e.child_elements()
            .map(|x| visible_heading(x, &HashSet::new()))
            .collect::<Vec<_>>()
            .join(" ")
    };
    if !label.bytes().any(|b| b.is_ascii_digit()) || text.contains(&label) {
        return None;
    }
    let before = &text[..offset];
    let start = before
        .strip_suffix("\n\n")
        .and_then(|s| s.strip_suffix(&raw))
        .filter(|s| s.is_empty() || s.ends_with("\n\n"))
        .map_or(offset, str::len);
    text.replace_range(start..offset, &format!("{label}\n\n"));
    Some(())
}

pub(super) fn restore(doc: &Html, text: &mut String) {
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
    {
        match e.value().name() {
            "summary" => {
                indicator(e, text);
            }
            "div"
                if named(e, "c-bullets")
                    || e.attr("id") == Some("keypoint-content") && named(e, "keypoint-lists") =>
            {
                list(e, text);
            }
            _ => {}
        }
    }
}
