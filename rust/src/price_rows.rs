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

fn quote_control(e: ElementRef) -> bool {
    use std::sync::LazyLock;
    static OTHER: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)(?:^|[-_\s])(?:ticker|live|offers?|carousel)(?:$|[-_\s])").unwrap()
    });
    id_or_class(e).any(|s| OTHER.is_match(s))
        || e.attr("aria-live").is_some()
        || e.attr("data-ticker").is_some()
        || e.attr("disabled").is_some()
        || e.attr("aria-disabled")
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
        || matches!(e.attr("role"), Some("timer" | "status" | "log"))
        || e.attr("itemtype").is_some_and(|s| s.ends_with("/Offer"))
}

// A short label and its price may be separate, unscored blocks. Bind
// them to already selected text without letting them compete as prose.
pub(super) fn compact(
    doc: &Html,
    url: &str,
    article: &mut super::Article,
    denied: impl FnOnce() -> bool,
) {
    use super::story_focus::{ambiguous_inline, foreign_report, joined_digits};
    use std::sync::LazyLock;
    static CELL: LazyLock<scraper::Selector> =
        LazyLock::new(|| scraper::Selector::parse("li:first-child > :nth-child(2)").unwrap());
    static AMOUNT: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^\p{Sc}\s*\d+(?:[.,]\d+| \d{3})*$").unwrap());
    let body = &mut article.text;
    let blocked = |e: ElementRef| {
        excluded(e) || super::owner_layout::disputed_report(e, url) || quote_control(e)
    };
    let caption = |tag: &str| matches!(tag, "p" | "h2" | "h3" | "h4" | "h5" | "h6");
    // Skip empty layout slots, never a visible qualifier.
    let image_label = |e: ElementRef| {
        e.value().name() == "img" && e.attr("alt").is_some_and(|s| !s.trim().is_empty())
    };
    let content = |n: &ego_tree::NodeRef<'_, scraper::Node>| match ElementRef::wrap(*n) {
        Some(e) => {
            !matches!(e.value().name(), "script" | "style")
                && (e.text().any(|s| !s.trim().is_empty())
                    || e.descendent_elements().any(image_label))
        }
        None => n.value().as_text().is_some_and(|s| !s.trim().is_empty()),
    };
    // Avoid paying for a page-wide lock or ownership scan on unrelated lists.
    let Some((panel, heading, prior, cue)) = doc
        .select(&CELL)
        .filter(|c| AMOUNT.is_match(&words(*c)))
        .take(24)
        .flat_map(|c| c.ancestors().take(7).filter_map(ElementRef::wrap))
        .filter(|p| matches!(p.value().name(), "div" | "section"))
        .find_map(|panel| {
            let previous = panel
                .prev_siblings()
                .find(content)
                .and_then(ElementRef::wrap)
                .filter(|e| e.value().name() == "p")?;
            let heading = panel
                .descendent_elements()
                .find(|e| caption(e.value().name()))?;
            let (prior, cue) = (words(previous), words(heading));
            ((40..=2400).contains(&prior.len())
                && cue.len() <= 240
                && !blocked(previous)
                && body.contains(&format!("{prior}\n\n{cue}\n\n")))
            .then_some((panel, heading.id(), prior, cue))
        })
    else {
        return;
    };
    let nodes = || doc.root_element().descendent_elements();
    let mut heads = nodes().filter(|n| n.value().name() == "h1");
    let Some(head) = heads.next() else { return };
    let owner = |e: ElementRef| {
        e.ancestors()
            .filter_map(ElementRef::wrap)
            .find(|n| foreign_report(*n, url))
            .map(|n| n.id())
    };
    // A lock badge on an unrelated link describes its destination.
    // Explicit access denials and any locks in this panel still apply.
    if denied()
        || heads.next().is_some()
        || words(head) != article.title
        || blocked(head)
        || owner(head) != owner(panel)
        || nodes().any(|e| {
            access_marker(e)
                && (super::explicit_denial(e)
                    || !e
                        .ancestors()
                        .take(2)
                        .filter_map(ElementRef::wrap)
                        .any(|a| a.value().name() == "a" && a.attr("href").is_some()))
        })
        || panel
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|e| blocked(e) || e.value().name() == "a")
    {
        return;
    }
    // Two copies can share a selected heading but disagree on prices.
    // A short note just outside the panel may also qualify the amounts.
    if nodes().any(|e| e.id() != heading && caption(e.value().name()) && words(e) == cue)
        || panel.next_siblings().find(content).is_some_and(|n| {
            ElementRef::wrap(n).is_none_or(|e| {
                matches!(
                    e.value().name(),
                    "small" | "span" | "strong" | "em" | "time"
                )
            })
        })
    {
        return;
    }
    // Disclosures with ancillary links need a local, enabled control.
    // No link can supply a label or a value.
    if panel.descendent_elements().any(|e| e.value().name() == "a")
        && !panel.child_elements().last().is_some_and(|a| {
            a.value().name() == "a"
                && named(a, "toggle")
                && !words(a).is_empty()
                && a.attr("onclick").is_none()
                && a.attr("data-href").is_none()
                && a.attr("href")
                    .is_some_and(|s| matches!(s.trim_end_matches(';'), "#" | "javascript:void(0)"))
        })
    {
        return;
    }
    let stop = super::stopwords(&article.language);
    let terms = |s: &str| {
        s.split(|c: char| !c.is_alphabetic())
            .filter(|w| w.chars().nth(2).is_some())
            .map(str::to_lowercase)
            .filter(|w| !stop.contains(w.as_str()))
            .collect::<super::HashSet<_>>()
    };
    let (headline, prose) = (terms(&article.title), terms(&prior));
    let mut subjects = terms(&cue);
    subjects.retain(|w| headline.contains(w) && prose.contains(w));
    let mut labels = super::HashSet::new();
    let mut rows = vec![];
    let mut open = false;
    let mut prefix = String::new();
    for node in panel.descendants() {
        // A stray note can change the unit or the terms of the quote.
        // Account for every visible text node except the ancillary links.
        let Some(item) = ElementRef::wrap(node) else {
            if node.value().as_text().is_some_and(|s| !s.trim().is_empty())
                && !node
                    .ancestors()
                    .take_while(|n| n.id() != panel.id())
                    .filter_map(ElementRef::wrap)
                    .any(|e| caption(e.value().name()) || matches!(e.value().name(), "a" | "li"))
            {
                return;
            }
            continue;
        };
        let tag = item.value().name();
        if foreign_report(item, url)
            || ambiguous_inline(item)
            || caption(tag) && joined_digits(item)
            || tag != "svg" && blocked(item)
            || image_label(item)
        {
            return;
        }
        // Ignore only navigation after a list. A link can also carry a
        // date, unit, attribution or correction, or wrap a different story.
        if tag == "a"
            && (rows.is_empty()
                || !prefix.is_empty()
                || item.attr("href").is_none()
                || !matches!(
                    words(item).to_ascii_lowercase().as_str(),
                    "more" | "view more" | "see more" | "read more" | "show more" | "show"
                ))
        {
            return;
        }
        if item.id() == heading {
            open = true;
        } else if caption(tag) {
            let line = words(item);
            if line.is_empty() {
                continue;
            }
            // Never put prices ahead of a selected correction. Keep each
            // unselected date or group heading with the rows it qualifies.
            if body.split("\n\n").any(|p| p == line) {
                open = false;
            } else if !open || prefix.len() + line.len() > 480 {
                return;
            } else {
                prefix.push_str(&line);
                prefix.push_str("\n\n");
            }
        }
        if tag != "li" {
            continue;
        }
        let mut fields = item.child_elements();
        let Some((key, value)) = fields.next().zip(fields.next()) else {
            return;
        };
        if !open
            || fields.next().is_some()
            || rows.len() == 24
            || item
                .children()
                .any(|n| n.value().as_text().is_some_and(|s| !s.trim().is_empty()))
            || item.descendent_elements().any(|e| {
                !matches!(
                    e.value().name(),
                    "li" | "div" | "span" | "sup" | "strong" | "b" | "i" | "img"
                )
            })
        {
            return;
        }
        let (label, amount) = (words(key), words(value));
        if !label.contains(char::is_numeric)
            || joined_digits(key)
            || label.len() > 120
            || amount.len() > 48
            || !AMOUNT.is_match(&amount)
            // A separate currency symbol is fine. Never concatenate
            // superscript cents or a footnote into the price.
            || value.text().filter(|s| s.contains(char::is_numeric)).nth(1).is_some()
            || body.contains(&amount)
            || terms(&label).is_disjoint(&subjects)
            || !labels.insert(label.to_lowercase().replace(char::is_whitespace, ""))
        {
            return;
        }
        rows.push(format!("{prefix}{label} {amount}"));
        prefix.clear();
    }
    if prefix.is_empty() {
        patch(body, &cue, &rows);
    }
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

// A separated sign or percent marker still qualifies the number. Check
// both sides in the selected prose, including across inline elements.
fn repeats(line: &str, amount: &str) -> bool {
    line.match_indices(amount).any(|(at, _)| {
        let before = &line[..at];
        let after = &line[at + amount.len()..];
        let after = after.strip_prefix(['.', ',', '،', '؛']).unwrap_or(after);
        (before.is_empty() || before.ends_with(char::is_whitespace))
            && (after.is_empty() || after.starts_with(char::is_whitespace))
            && !before
                .trim_end()
                .ends_with(['+', '-', '−', '–', '±', '(', '（'])
            && !after
                .trim_start()
                .starts_with(['%', '٪', '％', '‰', ')', '）'])
    })
}

// Paragraphs separate words even when the source has no whitespace
// between tags. Do not concatenate digits, footnotes or mixed blocks.
fn cell_text(cell: ElementRef) -> Option<String> {
    if cell.attr("colspan").is_some() || super::story_focus::joined_digits(cell) {
        return None;
    }
    if cell
        .descendent_elements()
        .filter(|n| n.value().name() == "p")
        .nth(1)
        .is_none()
    {
        return Some(words(cell));
    }
    if cell
        .children()
        .any(|n| n.value().as_text().is_some_and(|s| !s.trim().is_empty()))
        || cell.child_elements().any(|e| e.value().name() != "p")
    {
        return None;
    }
    let parts = cell.child_elements().map(words).collect::<Vec<_>>();
    parts
        .iter()
        .all(|s| {
            s.contains(char::is_alphanumeric)
                && s.chars().all(|c| c.is_alphanumeric() || c.is_whitespace())
        })
        .then(|| parts.join(" "))
}

static OTHER: super::LazyLock<super::Regex> = super::LazyLock::new(|| {
    super::Regex::new(r"(?i)(?:^|[-_\s])(?:dashboard|recommendations?|suggestions?|surveys?|revoked|retracted)(?:$|[-_\s])").unwrap()
});

// A generic lowercase description is weak evidence. A title-cased
// caption inside a longer proper name is not an exact subject match.
// Adjacent calendar labels can precede an otherwise complete name.
fn complete_subject(text: &str, title: &str, lead: ElementRef) -> bool {
    let language = lead
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find_map(|n| n.attr("lang"))
        .unwrap_or("en");
    let stop = super::stopwords(language);
    let adjacent = |s: &str| {
        s.starts_with(char::is_uppercase)
            && s.ends_with(char::is_alphabetic)
            && !stop.contains(s.to_lowercase().as_str())
            && s.parse::<chrono::Weekday>().is_err()
            && s.parse::<chrono::Month>().is_err()
    };
    if !title
        .chars()
        .any(|c| c.is_alphabetic() && !c.is_lowercase())
    {
        return false;
    }
    let named = format!(" {title} ");
    text.match_indices(&named).any(|(at, _)| {
        !title
            .split_whitespace()
            .all(|s| s.starts_with(char::is_uppercase))
            || !(text[..at]
                .split_whitespace()
                .next_back()
                .is_some_and(adjacent)
                || text[at + named.len()..]
                    .split_whitespace()
                    .next()
                    .is_some_and(adjacent))
    })
}

// A continuation must not switch to a different report or live panel.
// Check page labels only when the wrapper itself must prove ownership.
fn competing_series(label: &str) -> bool {
    static SEPARATE: super::LazyLock<super::Regex> = super::LazyLock::new(|| {
        super::Regex::new(concat!(
            r"(?i)(?:^|[-_\s])(?:withdrawn|(?:other|next|related|suggested)[-_\s]?",
            r"(?:stor(?:y|ies)|articles?|reports?|news)|\w*(?:dashboard|watchlist)|price[-_]?board)(?:$|[-_\s])"
        )).unwrap()
    });
    super::WIDGET.is_match(label) || OTHER.is_match(label) || SEPARATE.is_match(label)
}

// A caption spanning the first row can play the same role as <caption>.
// Require a complete series of labeled values. The first series must
// repeat both a subject phrase and an exact amount from the selected text.
fn measurements(table: ElementRef, context: &str, lead: Option<ElementRef>) -> Option<String> {
    static VALUE: super::LazyLock<super::Regex> =
        super::LazyLock::new(|| super::Regex::new(r"^[+−-]?\d+[.,٫]\d+[%٪]?$").unwrap());
    let mut rows = table
        .descendent_elements()
        .filter(|e| e.value().name() == "tr")
        .peekable();
    let mut captions = table
        .child_elements()
        .filter(|c| c.value().name() == "caption");
    let (title, width) = if let Some(caption) = captions.next() {
        if captions.next().is_some() {
            return None;
        }
        (words(caption), rows.peek()?.child_elements().count())
    } else {
        let mut header = rows.next()?.child_elements();
        let heading = header.next()?;
        if header.next().is_some() {
            return None;
        }
        (words(heading), heading.attr("colspan")?.parse().ok()?)
    };
    if !(2..=3).contains(&width) || title.chars().nth(7).is_none() || title.len() > 256 {
        return None;
    }
    let text = format!(" {} ", normalize(context.trim_end_matches([':', '：'])));
    let named = |name: &str| text.contains(&format!(" {name} "));
    if let Some(lead) = lead {
        title
            .split_whitespace()
            .filter(|v| v.contains(char::is_alphabetic))
            .nth(1)?;
        // A caption may start with a descriptor. Only drop it when the
        // remainder repeats a linked name and its preceding noun in full.
        if !complete_subject(&text, &title, lead) {
            let (prefix, subject) = title.split_once(' ')?;
            let (_, opening) = context.split_once(' ')?;
            if prefix.starts_with(char::is_uppercase)
                || !opening.starts_with(&format!("{subject} "))
            {
                return None;
            }
            let mut links = lead
                .descendent_elements()
                .filter(|n| n.value().name() == "a");
            let anchor = links.next()?;
            anchor.attr("href").filter(|h| !h.trim().is_empty())?;
            let link = words(anchor);
            if links.next().is_some()
                || link.split_whitespace().nth(1).is_none()
                || !subject.ends_with(&format!(" {link}"))
                || !named(subject)
            {
                return None;
            }
        }
    } else {
        let cue = context.strip_suffix([':', '：'])?.trim();
        // Either the cue is the caption, or it introduces and qualifies it.
        // A separate recommendation can end with another company's name.
        if context.len() > 480
            || !named(&title)
            || (cue != title && cue.ends_with(&title))
            || super::NOISE.is_match(cue)
            || competing_series(cue)
        {
            return None;
        }
    }
    let mut lines = vec![title];
    let mut repeated = false;
    for row in rows {
        let cells = row.child_elements().collect::<Vec<_>>();
        if cells.len() != width {
            return None;
        }
        let fields = cells
            .iter()
            .copied()
            .map(cell_text)
            .collect::<Option<Vec<_>>>()?;
        let amount = &fields[1];
        if !fields[0].contains(char::is_alphabetic)
            || !VALUE.is_match(amount)
            || !amount.starts_with(['-', '−'])
                && cells[1]
                    .descendent_elements()
                    .any(|n| super::named(n, "minus"))
            || cells[1]
                .text()
                .filter(|s| !s.trim().is_empty())
                .nth(1)
                .is_some()
            || fields.get(2).is_some_and(|s| !s.contains(char::is_numeric))
            || fields.iter().any(|s| s.len() > 256)
        {
            return None;
        }
        // The same uninterrupted number must exist in the source and
        // the selected text. A removed sign cannot corroborate the amount.
        repeated |= repeats(context, amount)
            && lead.is_some_and(|p| p.text().any(|line| repeats(line, amount)));
        lines.push(fields.join(" "));
    }
    (lines.len() >= 4 && (lead.is_none() || repeated)).then(|| lines.join("\n"))
}

// Only a fragment without a page identity of its own can rely on a
// table to establish ownership. Require dated observations, since an
// invitation and a list of plan prices also share a name and an amount.
pub(super) fn standalone_report(
    wrapper: ElementRef,
    lead: ElementRef,
    line: &str,
    page: &super::layout_recovery::Page,
) -> Option<()> {
    fn observation_date(cell: ElementRef) -> bool {
        let date = words(cell);
        super::decks::calendar_date(&date).is_some()
            || date.rsplit_once(' ').is_some_and(|(_, year)| {
                year.len() == 4
                    && year.bytes().all(|b| b.is_ascii_digit())
                    && chrono::NaiveDate::parse_from_str(&date, "%d %B %Y").is_ok()
            })
    }
    let head = page
        .doc
        .root_element()
        .child_elements()
        .find(|n| n.value().name() == "head")?;
    let table = wrapper.child_elements().last()?;
    // A native caption is outside the rows. Only a spanning title takes
    // the first row in place of a dated observation.
    let captioned = table
        .child_elements()
        .any(|n| n.value().name() == "caption");
    if head.child_elements().next().is_some()
        || id_or_class(wrapper).any(competing_series)
        || !line.ends_with(super::SENTENCE_ENDS)
        || super::public_previews::service_prompt(line)
        || table.value().name() != "table"
        || wrapper
            .child_elements()
            .filter(|n| n.value().name() == "table")
            .nth(1)
            .is_some()
        || table
            .descendent_elements()
            .take(513)
            .filter(|n| n.value().name() == "tr")
            .skip(usize::from(!captioned))
            .any(|row| !row.child_elements().nth(2).is_some_and(observation_date))
    {
        return None;
    }
    closing_tables(lead, line, page).map(|_| ())
}

// Validate each table separately. A trailing recommendation, advertisement
// or second story cannot supply rows or disqualify a verified first table.
pub(super) fn closing_tables(
    lead: ElementRef,
    copy: &str,
    page: &super::layout_recovery::Page,
) -> Option<String> {
    if copy.len() > 8192 || !copy.contains(char::is_numeric) || copy.chars().nth(39).is_none() {
        return None;
    }
    let disputed = |n: ElementRef| {
        let role = match n.value().name() {
            "table" => "table",
            "tr" => "row",
            "td" => "cell",
            "thead" | "tbody" => "rowgroup",
            _ => "",
        };
        quote_control(n)
            || super::owner_layout::disputed_data(n, page.url)
            || n.attr("role")
                .is_some_and(|r| r != role && !matches!(r, "main" | "region"))
            || n.value()
                .attrs()
                .any(|(k, _)| k.starts_with("on") || k == "data-password-protected")
            || id_or_class(n).any(|s| super::WIDGET.is_match(s) || OTHER.is_match(s))
    };
    let mut pieces = Vec::new();
    let mut region = Vec::new();
    'tail: for sibling in lead
        .next_siblings()
        .filter(|n| !n.value().as_text().is_some_and(|s| s.trim().is_empty()))
    {
        let Some(e) = ElementRef::wrap(sibling) else {
            break;
        };
        let blank = matches!(e.value().name(), "p" | "div")
            && e.children()
                .all(|n| n.value().as_text().is_some_and(|s| s.trim().is_empty()));
        let expected = if pieces.len() % 2 == 0 { "table" } else { "p" };
        if !blank && e.value().name() != expected {
            break;
        }
        const STATIC: &[&str] = &[
            "thead", "tbody", "caption", "tr", "td", "th", "p", "strong", "b", "span", "em", "i",
        ];
        for n in e.descendent_elements() {
            if region.len() == 512
                || (n != e && !STATIC.contains(&n.value().name()))
                || n.value().attrs().any(|(k, _)| {
                    matches!(
                        k,
                        "rowspan"
                            | "headers"
                            | "scope"
                            | "aria-labelledby"
                            | "aria-describedby"
                            | "aria-owns"
                            | "itemprop"
                            | "title"
                    ) || k.starts_with("data-") && k != "data-layout"
                })
                || if n.value().name() == "table" {
                    id_or_class(n).any(competing_series)
                } else {
                    id_or_class(n).any(|s| NOISE.is_match(s))
                }
                || super::story_focus::foreign_report(n, page.url)
                || disputed(n)
            {
                break 'tail;
            }
            region.push(n);
        }
        if !blank {
            pieces.push((e, region.len()));
        }
    }
    let (&(first, mut end), rest) = pieces.split_first()?;
    let first_end = end;
    let mut blocks = vec![measurements(first, copy, Some(lead))?];
    for pair in rest.chunks_exact(2) {
        let (intro, _) = pair[0];
        let (table, limit) = pair[1];
        let cue = words(intro);
        // Beyond the original subject, require continuous editorial markup.
        if table.attr("class") != first.attr("class") {
            break;
        }
        let Some(grid) = measurements(table, &cue, None) else {
            break;
        };
        blocks.extend([cue, grid]);
        end = limit;
    }
    region.truncate(end);
    let root = page.doc.root_element();
    let extra = lead
        .descendent_elements()
        .chain(lead.ancestors().filter_map(ElementRef::wrap));
    for n in extra {
        if region.len() == 512 || disputed(n) {
            return None;
        }
        region.push(n);
    }
    if normalize(copy) != normalize(&super::text_with_breaks(lead))
        || !page.agrees("access", false, |s| matches!(s, "public" | "free"))
        || !page.agrees("premium", false, |s| matches!(s, "false" | "0"))
        || !page.permits_recovery()
        || root
            .descendent_elements()
            .any(|n| access_marker(n) || id_or_class(n).any(|s| RESTRICTED.is_match(s)))
    {
        return None;
    }
    // A stylesheet can hide a later table while leaving the original
    // series visible. Validate the first independently in that case.
    if super::owner_layout::styled_measurement(root, &region) {
        if end == first_end {
            return None;
        }
        region.drain(first_end..end);
        if super::owner_layout::styled_measurement(root, &region) {
            return None;
        }
        blocks.truncate(1);
    }
    Some(blocks.join("\n\n"))
}
