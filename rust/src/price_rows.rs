//! Short price rows may get zero prose score even when the introductory
//! paragraph or both surrounding headings were selected.
use super::{access_marker, hidden_control, id_or_class, named, normalize, NOISE, RESTRICTED};
use scraper::{ElementRef, Html};

fn excluded(e: ElementRef) -> bool {
    hidden_control(e)
        || access_marker(e)
        || matches!(
            e.value().name(),
            "aside"
                | "nav"
                | "footer"
                | "template"
                | "script"
                | "style"
                | "form"
                | "noscript"
                | "button"
                | "dialog"
        )
        || id_or_class(e)
            .any(|s| RESTRICTED.is_match(s) || (e.value().name() != "body" && NOISE.is_match(s)))
        || super::sponsored_element(e)
        || named(e, "sidebar")
}
fn words(e: ElementRef) -> String {
    normalize(&e.text().collect::<String>())
}

// Short items rarely look like prose on their own. A colon at the end of
// the selected report can introduce them. Verify the preceding selection
// and require a single adjacent, unlinked list.
pub(super) fn final_list(doc: &Html, url: &str, body: &mut String) {
    let Some((before, cue)) = body.rsplit_once("\n\n") else {
        return;
    };
    let previous = before.rsplit("\n\n").next().unwrap_or_default();
    if cue.chars().nth(19).is_none() {
        return;
    }
    let blocked = |e: ElementRef| {
        excluded(e)
            || super::story_focus::conflicts(e, url)
            || super::hidden(e, true, &Default::default(), false, false)
            // Malformed, nested class assignments can disguise a signup
            // widget and parse as an unrelated attribute.
            || e.attr("class").is_some_and(|s| s.contains("class="))
            || named(e, "nav")
            || named(e, "comments")
            || e.attr("aria-label").is_some_and(|v| NOISE.is_match(v))
    };
    let mut leads = doc
        .root_element()
        .descendent_elements()
        .filter(|e| e.value().name() == "p" && words(*e) == cue);
    let Some(lead) = leads.next() else { return };
    if leads.next().is_some()
        || lead
            .descendent_elements()
            .chain(lead.ancestors().filter_map(ElementRef::wrap))
            .any(blocked)
    {
        return;
    }
    fn content(n: &ego_tree::NodeRef<'_, scraper::Node>) -> bool {
        n.value().is_element() || n.value().as_text().is_some_and(|s| !s.trim().is_empty())
    }
    fn sole_child(wrapper: ElementRef) -> Option<ElementRef> {
        let mut nodes = wrapper.children().filter(content);
        let child = ElementRef::wrap(nodes.next()?)?;
        (wrapper.value().name() == "div" && nodes.next().is_none()).then_some(child)
    }
    let adjacent = || {
        if let Some(next) = lead.next_siblings().find(content) {
            previous.chars().nth(39)?;
            let p = lead
                .prev_siblings()
                .filter_map(ElementRef::wrap)
                .find(|e| e.value().name() == "p")?;
            return ElementRef::wrap(next).filter(|_| words(p) == previous && !blocked(p));
        }
        // Some editors wrap each paragraph and list in a separate div.
        // Require the entire preceding list to be in the selected report.
        let wrapper = lead.parent().and_then(ElementRef::wrap)?;
        let prior = ElementRef::wrap(wrapper.prev_siblings().find(content)?)?;
        let next = ElementRef::wrap(wrapper.next_siblings().find(content)?)?;
        let first = sole_child(prior)?;
        let second = sole_child(next)?;
        let mut selected = before.rsplit("\n\n");
        if sole_child(wrapper)? != lead
            || blocked(prior)
            || blocked(next)
            || blocked(first)
            || first.value().name() != second.value().name()
            || first.child_elements().nth(2).is_none()
            || first
                .children()
                .rev()
                .filter_map(ElementRef::wrap)
                .any(|item| {
                    item.value().name() != "li"
                        || selected.next().is_none_or(|line| words(item) != line)
                })
        {
            return None;
        }
        Some(second)
    };
    let Some(list) = adjacent() else { return };
    if !matches!(list.value().name(), "ul" | "ol")
        || blocked(list)
        || list
            .children()
            .any(|n| n.value().as_text().is_some_and(|s| !s.trim().is_empty()))
    {
        return;
    }
    let mut rows = Vec::new();
    for item in list.child_elements() {
        if rows.len() == 40
            || item.value().name() != "li"
            || blocked(item)
            || item.descendent_elements().skip(1).any(|e| {
                blocked(e)
                    || !matches!(
                        e.value().name(),
                        "em" | "strong" | "span" | "b" | "i" | "sup" | "sub"
                    )
            })
        {
            return;
        }
        let line = words(item);
        if !line.chars().any(char::is_alphabetic)
            || line.len() > 480
            || line.contains('…')
            || line.ends_with("...")
            || rows.contains(&line)
            || matches!(
                line.to_lowercase().as_str(),
                "read more"
                    | "home"
                    | "latest news"
                    | "sign in"
                    | "sign up"
                    | "subscribe"
                    | "related articles"
            )
        {
            return;
        }
        rows.push(line);
    }
    let anchor = cue.to_owned();
    patch(body, &anchor, &rows);
}

fn row(s: &str) -> bool {
    s.split_once(':').is_some_and(|(label, value)| {
        label.chars().any(char::is_alphabetic)
            && label.len() <= 120
            && value.len() <= 220
            && value.chars().any(char::is_numeric)
    })
}
fn patch(body: &mut String, anchor: &str, rows: &[String]) {
    if rows.len() < 3 || anchor.chars().count() < 12 || body.matches(anchor).count() != 1 {
        return;
    }
    let Some(i) = body.find(anchor) else { return };
    let mut end = i + anchor.len();
    if !(i == 0 || body[..i].ends_with("\n\n"))
        || !(end == body.len() || body[end..].starts_with("\n\n"))
    {
        return;
    }
    // Some of the longer rows can already be present. Replace exactly
    // that subsequence, never delete intervening comments or prose.
    for line in rows {
        if body[end..]
            .strip_prefix("\n\n")
            .is_some_and(|s| s.starts_with(line))
        {
            end += line.len() + 2;
        } else if body.contains(line) {
            return;
        }
    }
    if end != body.len() && !body[end..].starts_with("\n\n") {
        return;
    }
    body.replace_range(i + anchor.len()..end, &format!("\n\n{}", rows.join("\n\n")));
}

pub(super) fn restore(doc: &Html, body: &mut String) {
    for lead in doc
        .root_element()
        .descendent_elements()
        .filter(|e| matches!(e.value().name(), "p" | "div" | "h3"))
    {
        let tag = lead.value().name();
        if tag == "div" && !lead.child_elements().all(|e| e.value().name() == "strong") {
            continue;
        }
        let mut next = lead.next_siblings().filter_map(ElementRef::wrap);
        let Some(first) = next.next() else { continue };
        if !matches!(
            (tag, first.value().name()),
            ("h3" | "p", "p") | ("div" | "h3", "div")
        ) {
            continue;
        }
        let anchor = if tag == "p" {
            normalize(lead.text().last().unwrap_or_default())
        } else {
            words(lead)
        };
        if anchor.len() < 12
            || !body.contains(&anchor)
            || !std::iter::once(lead)
                .chain(lead.ancestors().filter_map(ElementRef::wrap))
                .any(|e| {
                    e.value().name() == "article"
                        || named(e, "article-content")
                        || named(e, "articleContent")
                })
            || lead.ancestors().filter_map(ElementRef::wrap).any(excluded)
            || excluded(lead)
        {
            continue;
        }
        if tag == "p" {
            if !anchor.ends_with(':')
                || excluded(first)
                || !first
                    .child_elements()
                    .all(|e| e.value().name() == "br" && !excluded(e))
            {
                continue;
            }
            let rows: Vec<_> = first
                .text()
                .map(normalize)
                .filter(|s| !s.is_empty())
                .collect();
            if rows.iter().all(|s| row(s)) {
                patch(body, &anchor, &rows)
            }
            continue;
        }
        let mut rows = Vec::new();
        for e in std::iter::once(first).chain(next).take(128) {
            if excluded(e) {
                break;
            }
            if first.value().name() == "div" {
                if e.value().name() != "div" || e.child_elements().next().is_some() {
                    break;
                }
            } else {
                if e.value().name() != "p" {
                    break;
                }
                let mut children = e.child_elements();
                let Some(link) = children.next() else { break };
                if link.value().name() != "a"
                    || link.attr("href").is_none()
                    || excluded(link)
                    || link.child_elements().next().is_some()
                    || children.next().is_some()
                    || !words(e)
                        .strip_prefix(&words(link))
                        .is_some_and(|s| s.trim_start().starts_with(':'))
                {
                    break;
                }
            }
            let line = words(e);
            if line.is_empty() {
                continue;
            }
            if !row(&line) {
                break;
            }
            rows.push(line);
        }
        patch(body, &anchor, &rows);
    }
}

// Layout-style numeric tables are normally skipped. Require the final
// paragraph to name the leading entries and their exact values in order.
pub(super) fn ranking(doc: &Html, body: &mut String) {
    let Some(last) = body.rsplit("\n\n").next() else {
        return;
    };
    if last.len() < 50 || last.matches('.').count() < 2 {
        return;
    }
    for table in doc
        .root_element()
        .descendent_elements()
        .filter(|e| e.value().name() == "table" && e.attr("cellpadding") == Some("0"))
    {
        let mut prev = table.prev_siblings().filter_map(ElementRef::wrap).take(2);
        let Some(p) = prev.find(|e| e.value().name() != "p" || !words(*e).is_empty()) else {
            continue;
        };
        if p.value().name() != "p"
            || words(p) != last
            || table
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|e| excluded(e) || e.value().name() == "table")
            || excluded(table)
            || table.descendent_elements().skip(1).any(|e| {
                !matches!(
                    e.value().name(),
                    "tr" | "td" | "th" | "thead" | "tbody" | "strong" | "span" | "p" | "b"
                ) || excluded(e)
            })
        {
            continue;
        }
        let rows: Vec<_> = table
            .descendent_elements()
            .filter(|e| e.value().name() == "tr")
            .take(101)
            .map(|r| r.child_elements().map(words).collect::<Vec<_>>())
            .collect();
        if rows.len() > 100 {
            continue;
        }
        let mut ranked = rows
            .iter()
            .skip_while(|r| r.first().is_none_or(|s| s != "1"));
        // The opening entry can be the grammatical subject of a full
        // sentence. Allow intervening words, but no other decimal value.
        let mut remaining = last;
        let mut agrees = |r: &Vec<String>| {
            if r.len() != 3
                || !r[1].chars().any(char::is_alphabetic)
                || !r[2].contains('.')
                || r[2].parse::<f64>().is_err()
            {
                return false;
            }
            let Some((_, after_name)) = remaining.split_once(&r[1]) else {
                return false;
            };
            let Some((gap, after)) = after_name.split_once(&r[2]) else {
                return false;
            };
            if gap.len() > 240
                || gap.contains('.')
                || !gap.ends_with(char::is_whitespace)
                || after.starts_with(char::is_numeric)
            {
                return false;
            }
            remaining = after;
            true
        };
        if !ranked.next().is_some_and(&mut agrees)
            || !ranked.next().is_some_and(|r| agrees(r) && r[0] == "2")
            || !ranked
                .clone()
                .next()
                .is_some_and(|r| r.len() == 3 && r[0] == "3")
            || !ranked.any(|r| {
                r.len() == 3
                    && r[2].contains('.')
                    && r[2].parse::<f64>().is_ok()
                    && !body.contains(&r[2])
            })
        {
            continue;
        }
        let data = rows
            .iter()
            .map(|r| r.join(" "))
            .collect::<Vec<_>>()
            .join("\n");
        body.push_str("\n\n");
        body.push_str(&data);
        return;
    }
}
