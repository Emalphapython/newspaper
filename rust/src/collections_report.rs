//! Recover collections only when the selected copy identifies their owner.
use super::{access_marker, hidden_control, id_or_class, named, normalize, RESTRICTED};
use scraper::{ElementRef, Html};

fn blocked(n: ElementRef) -> bool {
    hidden_control(n)
        || access_marker(n)
        || id_or_class(n).any(|v| RESTRICTED.is_match(v))
        || matches!(
            n.value().name(),
            "aside" | "nav" | "footer" | "template" | "script" | "style" | "form" | "dialog" | "a"
        )
}
fn prose(n: ElementRef) -> Option<String> {
    if n.ancestors().filter_map(ElementRef::wrap).any(blocked)
        || n.descendants().filter_map(ElementRef::wrap).any(blocked)
    {
        return None;
    }
    Some(normalize(&n.text().collect::<String>()))
}
pub(super) fn guide(doc: &Html, title: &str, current: &str) -> Option<String> {
    let mut grids = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|n| {
            named(*n, "grid")
                && n.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|m| m.value().name() == "main")
        });
    let grid = grids.next()?;
    let intro = prose(
        grid.prev_siblings()
            .filter_map(ElementRef::wrap)
            .find(|n| n.value().name() == "p" && named(*n, "intro"))?,
    )?;
    let count = grid.child_elements().count();
    if grids.next().is_some()
        || !(3..=100).contains(&count)
        || ![title, &intro]
            .iter()
            .all(|t| t.split_whitespace().any(|s| s.parse() == Ok(count)))
    {
        return None;
    }
    let mut lines = vec![intro];
    let mut matched = false;
    for card in grid.child_elements() {
        if card.value().name() != "article" || !named(card, "card") {
            return None;
        }
        let heading = card.child_elements().next()?;
        if heading.value().name() != "h3" {
            return None;
        }
        lines.push(prose(heading)?);
        for child in card.child_elements().skip(1) {
            if child
                .value()
                .classes()
                .any(|c| matches!(c, "ad" | "advertisement" | "related" | "promo"))
            {
                continue;
            }
            if named(child, "meta") {
                lines.push(prose(child)?);
            } else if child.value().name() == "p" {
                let t = prose(child)?;
                matched |= t.chars().nth(45).is_some() && current.contains(&t);
                lines.push(t);
            }
        }
    }
    matched.then(|| lines.join("\n\n"))
}
pub(super) fn release(doc: &Html, title: &str, current: &str) -> Option<String> {
    let nodes = || {
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
    };
    let desc = nodes()
        .find(|n| n.value().name() == "meta" && n.attr("name") == Some("description"))?
        .attr("content")?;
    if desc.chars().nth(59).is_none()
        || !nodes().any(|n| {
            named(n, "modal-body")
                && n.child_elements().any(|p| {
                    p.value().name() == "p"
                        && prose(p).is_some_and(|s| !s.is_empty() && current.ends_with(&s))
                })
        })
    {
        return None;
    }
    let panel = nodes().find(|n| named(*n, "metadata__container"))?;
    let fields = || panel.descendants().filter_map(ElementRef::wrap);
    (fields().any(|n| named(n, "value") && prose(n).as_deref() == Some(title))
        && fields().any(|n| n.value().name() == "p" && prose(n).as_deref() == Some(desc)))
    .then(|| desc.to_owned())
}

// A block editor can put a list or table in a sibling of two prose
// widgets. Require both surrounding lines to be consecutive in the winner.
pub(super) fn restore_blocks(doc: &Html, current: &mut String) {
    for grid in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| {
            named(*e, "elementor-widget-container")
                && e.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|p| named(p, "elementor-widget-theme-post-content"))
        })
    {
        let children = grid.child_elements().collect::<Vec<_>>();
        for group in children.windows(3) {
            let [before, block, after] = group else {
                continue;
            };
            if block.attr("class").is_some()
                || !block
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|n| matches!(n.value().name(), "ul" | "table"))
            {
                continue;
            }
            let (Some(a), Some(b)) = (prose(*before), prose(*after)) else {
                continue;
            };
            if a.is_empty() || b.is_empty() {
                continue;
            }
            let pair = format!("{a}\n\n{b}");
            if current.matches(&pair).count() != 1 || prose(*block).is_none() {
                continue;
            }
            let parts = block
                .descendants()
                .filter_map(ElementRef::wrap)
                .filter(|n| matches!(n.value().name(), "li" | "tr"))
                .map(|n| {
                    if n.value().name() == "li" {
                        normalize(&n.text().collect::<String>())
                    } else {
                        n.child_elements()
                            .map(|c| normalize(&c.text().collect::<String>()))
                            .collect::<Vec<_>>()
                            .join(" | ")
                    }
                })
                .collect::<Vec<_>>();
            if parts.len() >= 2 && parts.iter().all(|x| !x.is_empty() && !current.contains(x)) {
                *current =
                    current.replacen(&pair, &format!("{a}\n\n{}\n\n{b}", parts.join("\n\n")), 1)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn list_requires_two_consecutive_anchors_and_public_items() {
        let page = "<div class='elementor-widget-theme-post-content'><div class='elementor-widget-container'><div><h2>Forecast</h2></div><div><ul dir='ltr'><li>Tokyo grew 1%</li><li>London fell 3%</li></ul></div><div><h2>Markets</h2></div></div></div>";
        let restore = |html: &str, text: &str| {
            let mut body = text.to_owned();
            restore_blocks(&Html::parse_document(html), &mut body);
            body
        };
        let current = "Forecast\n\nMarkets";
        assert_eq!(
            restore(page, current),
            "Forecast\n\nTokyo grew 1%\n\nLondon fell 3%\n\nMarkets"
        );
        assert_eq!(
            restore(&page.replace("<li>", "<li hidden>"), current),
            current
        );
        assert_eq!(restore(page, "Markets"), "Markets");
    }
}
