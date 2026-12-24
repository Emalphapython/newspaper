use super::{
    access_marker, hidden, hidden_control, id_or_class, named, normalize, open_graph, ElementRef,
    HashSet, Html, RESTRICTED,
};

// Only replace an empty result or text entirely accounted for by the offer.
fn contains_lines(panel: ElementRef, selected: &str) -> bool {
    // Inline emphasis may split punctuation from a word, and buttons
    // between selected lines may have been omitted by the main extractor.
    let text: String = panel.text().flat_map(str::split_whitespace).collect();
    selected
        .lines()
        .all(|line| text.contains(&line.split_whitespace().collect::<String>()))
}

pub(super) fn recover(doc: &Html, selected: &str) -> Option<String> {
    let root = doc.root_element();
    let description = open_graph(root, "og:description").map(normalize);
    let segments = HashSet::new();
    let mut leads = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter_map(|e| {
            let prefix = e
                .value()
                .classes()
                .find_map(|c| c.strip_suffix("-paywall-preview"));
            let summary = selected.is_empty() && named(e, "summary") && description.is_some();
            if !summary && prefix.is_none() {
                return None;
            }
            let mut children = e.child_elements();
            let p = children.next()?;
            if p.value().name() != "p"
                || children.next().is_some()
                || p.child_elements().next().is_some()
            {
                return None;
            }
            let lead = normalize(&p.text().collect::<String>());
            if lead.chars().count() < 50
                || p.ancestors()
                    .filter_map(ElementRef::wrap)
                    .chain([p])
                    .any(|a| {
                        hidden_control(a)
                            || access_marker(a)
                            || (hidden(a, true, &segments, false, false)
                                && !(summary
                                    && a.value().name() == "div"
                                    && named(a, "head-and-caption")
                                    && a.attr("style").is_none()
                                    && a.value().classes().all(|c| {
                                        c == "head-and-caption" || c.ends_with("-detail")
                                    })
                                    && a.descendants()
                                        .filter_map(ElementRef::wrap)
                                        .any(|h| h.value().name() == "h1")))
                            || id_or_class(a).any(|v| {
                                v.split_ascii_whitespace().any(|token| {
                                    RESTRICTED.is_match(token)
                                        && !(a == e
                                            && token
                                                .strip_suffix("-paywall-preview")
                                                .is_some_and(|s| !RESTRICTED.is_match(s)))
                                })
                            })
                    })
            {
                return None;
            }
            if let Some(prefix) = prefix {
                let story = e.parent().and_then(ElementRef::wrap)?;
                if story.value().name() != "article" || story.attr("data-paid") != Some("true") {
                    return None;
                }
                let offer = format!("{prefix}-paywall-wrap");
                e.next_siblings().filter_map(ElementRef::wrap).find(|a| {
                    named(*a, &offer)
                        && contains_lines(*a, selected.strip_prefix(&lead).unwrap_or(selected))
                })?;
            } else if description.as_deref() != Some(&lead) {
                return None;
            }
            Some(lead)
        });
    let lead = leads.next()?;
    leads.next().is_none().then_some(lead)
}

// A disclosure card beside a locked article is not a successful extraction.
pub(super) fn disclosure_only(doc: &Html, selected: &str) -> bool {
    let elements = || {
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
    };
    let mut declarations = elements()
        .filter(|e| e.value().name() == "meta" && e.attr("itemprop") == Some("isAccessibleForFree"))
        .peekable();
    if declarations.peek().is_none() || !declarations.all(super::explicit_denial) {
        return false;
    }
    elements().any(|e| {
        e.value().name() == "h4"
            && e.attr("id")
                .is_some_and(|id| id.starts_with("disclosure-title"))
            && e.parent().and_then(ElementRef::wrap).is_some_and(|panel| {
                panel.value().name() == "div"
                    && panel.child_elements().next() == Some(e)
                    && !panel
                        .ancestors()
                        .chain(panel.descendants())
                        .filter_map(ElementRef::wrap)
                        .any(|a| a.value().name() == "article" || super::article_body(a))
                    && panel
                        .descendants()
                        .filter_map(ElementRef::wrap)
                        .any(|a| a.value().name() == "a" && a.attr("href").is_some())
                    && contains_lines(panel, selected)
            })
    })
}

// The selected story can start or end one block too soon. Extend only at
// matching paragraph boundaries, never from an unanchored nearby section.
pub(super) fn restore_sections(doc: &Html, selected: &str) -> Option<String> {
    use super::{next_element, unrelated_detail, NOISE};
    let first = selected.lines().next()?;
    let last = selected.lines().next_back()?;
    let public = |e: ElementRef| {
        e.ancestors()
            .filter_map(ElementRef::wrap)
            .chain([e])
            .all(|n| {
                !unrelated_detail(n)
                    && !id_or_class(n).any(|v| NOISE.is_match(v) || RESTRICTED.is_match(v))
            })
    };
    let plain = |e: ElementRef| normalize(&e.text().collect::<String>());
    let ordinal = |line: &str| {
        line.split_whitespace().next().and_then(|part| match part {
            "1" | "１" => Some(1),
            "2" | "２" => Some(2),
            _ => None,
        })
    };
    // Several captions may share the same header. Inspect its lead and
    // image once, even if none of those captions are usable.
    let mut headers = std::collections::HashMap::new();
    let mut additions = doc.root_element().descendent_elements().filter_map(|e| {
        let (at, addition) = match e.value().name() {
            "div" if named(e, "article-details-text") && last.len() >= 50 => {
                let next = next_element(e)?;
                if next.value().name() != "div"
                    || next.attr("class") != e.attr("class")
                    || !e
                        .ancestors()
                        .filter_map(ElementRef::wrap)
                        .any(|n| n.value().name() == "article")
                    || e.child_elements().next().is_some()
                    || !public(e)
                    || plain(e) != last
                {
                    return None;
                }
                (selected.len(), next)
            }
            "p" if named(e, "paragraph-indent") => {
                let section = e.parent().and_then(ElementRef::wrap)?;
                let next = next_element(section)?;
                let title = section.child_elements().next()?;
                let heading = next.child_elements().next()?;
                if section.value().name() != "section"
                    || next.value().name() != "section"
                    || title.value().name() != "h2"
                    || heading.value().name() != "h2"
                    || next_element(title) != Some(e)
                    || next_element(e).is_some()
                    || ordinal(&plain(title)) != Some(1)
                    || !public(title)
                    || ordinal(first) != Some(2)
                    || !public(heading)
                    || plain(heading) != first
                {
                    return None;
                }
                let p = next_element(heading)?;
                let opening = plain(p).split_whitespace().collect::<String>();
                let anchor = selected
                    .strip_prefix(first)?
                    .split_whitespace()
                    .flat_map(str::chars);
                if p.value().name() != "p"
                    || !public(p)
                    || opening.chars().count() < 20
                    || !anchor.take(opening.chars().count()).eq(opening.chars())
                {
                    return None;
                }
                (0, e)
            }
            "figcaption" if e.attr("itemprop") == Some("caption") && first.len() >= 50 => {
                let wrapper = e.parent().and_then(ElementRef::wrap)?;
                let head = wrapper.parent().and_then(ElementRef::wrap)?;
                if !named(wrapper, "caption")
                    || !named(head, "hasCaption")
                    || !*headers.entry(head.id()).or_insert_with(|| {
                        head.child_elements()
                            .any(|n| n.value().name() == "p" && plain(n) == first && public(n))
                            && head
                                .descendent_elements()
                                .any(|n| n.value().name() == "img")
                    })
                {
                    return None;
                }
                (first.len(), e)
            }
            _ => return None,
        };
        if addition.child_elements().next().is_some() || !public(addition) {
            return None;
        }
        let s = plain(addition);
        if s.chars().count() < 50 || selected.contains(&s) {
            return None;
        }
        Some((at, s))
    });
    let (at, text) = additions.next()?;
    if additions.next().is_some() {
        return None;
    }
    let (a, b) = selected.split_at(at);
    Some(
        [a.trim_end(), &text, b.trim_start()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"),
    )
}
