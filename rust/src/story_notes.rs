//! Recover short editorial blocks whose neighboring prose was selected.
use super::{hidden, named, next_element, unrelated_detail, visible_heading};
use scraper::{ElementRef, Html, Selector};
use std::{collections::HashSet, sync::LazyLock};

static NOTES: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("div.aref > a.aref-link, p > a[href^='https://']:only-child, .research-rich-text > h2[id^=research-section-], section > li > p > strong:first-child, p.wp-block-paragraph > strong > u, table > tbody > tr > td.xl65, article > p.ac-single-post--marquee--caption, .article_body > .article_contents > p#content_highlight, .ag-climate").unwrap()
});

fn plain(e: ElementRef) -> String {
    visible_heading(e, &HashSet::new())
}
fn safe(e: ElementRef) -> bool {
    !e.ancestors()
        .chain(e.descendants())
        .filter_map(ElementRef::wrap)
        .any(|n| {
            unrelated_detail(n)
                || (!(n == e && named(n, "ac-single-post--marquee--caption"))
                    && hidden(n, true, &HashSet::new(), false, false))
        })
}
fn before(e: ElementRef) -> Option<ElementRef> {
    e.prev_siblings().find_map(ElementRef::wrap)
}
fn parent(e: ElementRef) -> Option<ElementRef> {
    e.parent().and_then(ElementRef::wrap)
}

fn owner(e: ElementRef) -> Option<ElementRef> {
    e.ancestors()
        .filter_map(ElementRef::wrap)
        .find(|a| matches!(a.value().name(), "main" | "article"))
}

fn line_start(body: &str, line: &str) -> Option<usize> {
    if line.is_empty() {
        return None;
    }
    let mut offset = 0;
    for part in body.split('\n') {
        if part == line {
            return Some(offset);
        }
        offset += part.len() + 1;
    }
    None
}

fn insert_after(body: &mut String, anchor: &str, lines: Vec<String>) {
    if anchor.is_empty() || lines.is_empty() {
        return;
    }
    let Some(pos) = line_start(body, anchor) else {
        return;
    };
    let mut offset = pos + anchor.len();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if let Some(i) = line_start(&body[offset..], &line) {
            offset += i + line.len();
        } else if line_start(body, &line).is_none() {
            body.insert_str(offset, &format!("\n\n{line}"));
            offset += line.len() + 2;
        }
    }
}
// A linked heading is evidence only between two selected paragraphs.
// This keeps dated links in lists of related stories out of the body.
fn linked_note(link: ElementRef, body: &mut String) -> Option<()> {
    let note = parent(link)?;
    let previous = before(note)?;
    let mut next = next_element(note)?;
    if named(note, "aref") {
        if !named(previous, "titolo-articolo") || !link.attr("href")?.starts_with("/viewer?") {
            return None;
        }
        if named(next, "atitlesm") && plain(next).is_empty() {
            next = next_element(next)?;
        }
    } else {
        let text = note.first_child()?.value().as_text()?;
        static DATE: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"^\s*[A-Z][a-z]{2,8} [0-9]{1,2}, [12][0-9]{3} –\s*$").unwrap()
        });
        if !DATE.is_match(text) || previous.value().name() != "p" {
            return None;
        }
    }
    if next.value().name() != "p" || !safe(note) || !safe(previous) || !safe(next) {
        return None;
    }
    let start = plain(previous);
    let end = plain(next);
    let offset = line_start(body, &start)? + start.len();
    if end.len() >= 60
        && body[offset..].starts_with("\n\n")
        && line_start(&body[offset + 2..], &end) == Some(0)
    {
        insert_after(body, &start, vec![plain(note)]);
    }
    Some(())
}

pub(super) fn restore(doc: &Html, body: &mut String) {
    let mut tables = HashSet::new();
    for e in doc.select(&NOTES) {
        match e.value().name() {
            "a" => {
                linked_note(e, body);
            }
            "p" if named(e, "content_highlight") => {
                if body.starts_with("自動検索")
                    && next_element(e).is_some_and(|n| named(n, "guestNotice"))
                    && safe(e)
                {
                    let preview = plain(e);
                    if preview.ends_with('…') {
                        *body = preview;
                    }
                }
            }
            "p" => {
                let caption = plain(e);
                let Some(article) = parent(e) else { continue };
                // The marquee is outside the transcript. Require a selected
                // paragraph in this article before attaching the credit.
                if caption.starts_with("Image: ")
                    && !body.contains(&caption)
                    && e.child_elements().next().is_none()
                    && safe(e)
                    && article
                        .descendants()
                        .filter_map(ElementRef::wrap)
                        .filter(|p| p.value().name() == "p")
                        .any(|p| {
                            let line = plain(p);
                            line.len() >= 60
                                && line_start(body, &line).is_some()
                                && safe(p)
                                && p.ancestors()
                                    .filter_map(ElementRef::wrap)
                                    .find(|a| a.value().name() == "article")
                                    == Some(article)
                        })
                {
                    body.push_str("\n\n");
                    body.push_str(&caption);
                }
            }
            "div" if safe(e) => {
                let Some(scope) = owner(e) else { continue };
                let Some(title) = e.child_elements().find(|n| n.value().name() == "h3") else {
                    continue;
                };
                let label = plain(title);
                if label != "Climate"
                    || !scope
                        .descendants()
                        .filter_map(ElementRef::wrap)
                        .filter(|h| h.value().name() == "h2" && owner(*h) == Some(scope))
                        .any(|h| {
                            let q = plain(h);
                            q.starts_with("Questions people ask about ")
                                && line_start(body, &q).is_some()
                                && safe(h)
                        })
                {
                    continue;
                }
                let cards = e
                    .child_elements()
                    .filter(|c| named(*c, "ag-climate-card"))
                    .map(|c| c.child_elements().map(plain).collect::<Vec<_>>().join(" "))
                    .collect::<Vec<_>>();
                if line_start(body, &label).is_none()
                    && !cards.is_empty()
                    && body.starts_with("Questions people ask about ")
                {
                    body.insert_str(0, "Climate\n\n");
                }
                insert_after(body, "Climate", cards);
            }
            "td" => {
                let Some(table) = parent(e).and_then(parent).and_then(parent) else {
                    continue;
                };
                if !tables.insert(table.id()) || !safe(table) {
                    continue;
                }
                let rows = table
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .filter(|r| r.value().name() == "tr")
                    .map(|r| r.child_elements().map(plain).collect::<Vec<_>>().join(" "))
                    .collect::<Vec<_>>();
                if rows.len() < 4 {
                    continue;
                }
                let head = rows[..2].join(" ");
                let full = rows.join(" ");
                let formatted = rows.join("\n\n");
                if let Some(i) = line_start(body, &full) {
                    body.replace_range(i..i + full.len(), &formatted);
                } else if let Some(i) = line_start(body, &head) {
                    body.replace_range(i..i + head.len(), &formatted);
                } else if let (Some(a), Some(b)) = (before(table), next_element(table)) {
                    if line_start(body, &plain(b)).is_some() {
                        insert_after(body, &plain(a), rows);
                    }
                }
            }
            "strong" if plain(e).ends_with(':') => {
                let Some(section) = parent(e).and_then(parent).and_then(parent) else {
                    continue;
                };
                let Some(prev) = before(section) else {
                    continue;
                };
                let Some(next) = next_element(section) else {
                    continue;
                };
                if prev.value().name() != "section"
                    || next.value().name() != "section"
                    || !safe(section)
                {
                    continue;
                }
                let Some(a) = prev
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .find(|n| n.value().name() == "p")
                else {
                    continue;
                };
                insert_after(body, &plain(a), vec![plain(section)]);
            }
            "h2" if plain(e) == "Sources" && safe(e) => {
                let Some(prev) = before(e) else { continue };
                let mut lines = vec![plain(e)];
                for p in e.next_siblings().filter_map(ElementRef::wrap) {
                    if p.value().name() != "p"
                        || !plain(p).starts_with(&format!("{}. ", lines.len()))
                        || !safe(p)
                        || !p
                            .child_elements()
                            .any(|n| n.attr("href").is_some_and(|s| s.starts_with("https://")))
                    {
                        break;
                    }
                    lines.push(plain(p));
                }
                if lines.len() >= 3 {
                    insert_after(body, &plain(prev), lines);
                }
            }
            "u" if plain(e) == "DIARY" => {
                let Some(title) = parent(e).and_then(parent) else {
                    continue;
                };
                let Some(prev) = before(title) else { continue };
                let mut lines = vec![plain(title)];
                let mut cur = next_element(title);
                while let Some(day) = cur {
                    let Some(list) = next_element(day) else { break };
                    if !named(day, "wp-block-paragraph")
                        || !named(list, "wp-block-list")
                        || !safe(day)
                        || !safe(list)
                        || !plain(day).contains(|c: char| c.is_ascii_digit())
                    {
                        break;
                    }
                    lines.push(plain(day));
                    lines.extend(list.child_elements().map(plain));
                    cur = next_element(list);
                }
                if lines.len() >= 5 && safe(title) {
                    insert_after(body, &plain(prev), lines);
                }
            }
            _ => {}
        }
    }
}
