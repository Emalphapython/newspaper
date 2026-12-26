//! Recover short editorial details only alongside independently selected prose.
use super::{access_marker, hidden_control, next_element, normalize};
use scraper::{ElementRef, Html};

fn safe(e: ElementRef) -> bool {
    e.ancestors()
        .chain(e.descendants())
        .filter_map(ElementRef::wrap)
        .all(|n| {
            // A decorative empty icon in a byline has no text to recover.
            (!super::unrelated_detail(n)
                || (n.value().name() == "i"
                    && n.attr("aria-hidden") == Some("true")
                    && !n.has_children()
                    && !super::sponsored_element(n)
                    && !access_marker(n)))
                && !super::id_or_class(n).any(|c| super::RESTRICTED.is_match(c))
        })
}

fn previous(e: ElementRef<'_>) -> Option<ElementRef<'_>> {
    e.prev_siblings().find_map(ElementRef::wrap)
}

// Only attach to a unique, already selected paragraph. A roundup can cite
// the same wire multiple times, so check duplicates at the insertion point.
fn attach(text: &mut String, anchor: ElementRef, detail: ElementRef, before: bool) {
    if anchor.value().name() != "p" || !safe(detail) || !safe(anchor) {
        return;
    }
    let line = normalize(&detail.text().collect::<String>());
    if !(5..=600).contains(&line.len()) {
        return;
    }
    let para = normalize(&anchor.text().collect::<String>());
    if para.chars().nth(15).is_none() {
        return;
    }
    let Some(i) = selected(text, &para) else {
        return;
    };
    if before {
        if !text.contains(&line) {
            text.insert_str(i, &format!("{line}\n\n"));
        }
    } else {
        let end = i + para.len();
        if !text[end..].trim_start().starts_with(&line) {
            text.insert_str(end, &format!("\n\n{line}"));
        }
    }
}

fn selected(text: &str, para: &str) -> Option<usize> {
    let mut hits = text.match_indices(para).filter(|(i, _)| {
        (*i == 0 || text[..*i].ends_with("\n\n"))
            && (i + para.len() == text.len() || text[i + para.len()..].starts_with("\n\n"))
    });
    let (i, _) = hits.next()?;
    hits.next().is_none().then_some(i)
}

fn linked_credit(e: ElementRef) -> bool {
    let prefix = e.text().next().unwrap_or_default().trim();
    let label = matches!(
        prefix,
        "Source:" | "Via:" | "Πηγή:" | "المصدر:" | "Джерело:" | "Fonte:" | "Fuente:" | "Forrás:"
    );
    if !label && prefix != "Zdroj:" && !prefix.ends_with(" |") {
        return false;
    }
    let mut links = e.child_elements().filter(|a| a.value().name() == "a");
    let (Some(link), None) = (links.next(), links.next()) else {
        return false;
    };
    let bold_label = prefix == "Source:"
        && e.child_elements().count() == 2
        && previous(link).is_some_and(|s| s.value().name() == "strong" && s.text().eq(["Source:"]));
    let value = link.text().collect::<String>();
    (prefix.ends_with(" |") && value == "Read the original article")
        || (prefix == "Zdroj:" && value.contains('.') && !value.contains(' '))
        || (prefix == "Source:" && value.starts_with("Original report at "))
        || (label
            && (e.child_elements().count() == 1 || bold_label)
            && link
                .attr("href")
                .is_some_and(|url| url.starts_with("https://") || url.starts_with("http://"))
            && !value.trim().is_empty()
            && value.chars().count() <= 80
            && link
                .next_siblings()
                .all(|n| n.value().as_text().is_none_or(|s| s.trim().is_empty()))
            && editorial(e))
}

fn editorial(e: ElementRef) -> bool {
    safe(e)
        && e.ancestors()
            .filter_map(ElementRef::wrap)
            .take_while(|a| a.value().name() != "body")
            .chain(e.descendent_elements())
            .all(|n| !super::id_or_class(n).any(|c| super::NOISE.is_match(c)))
}

// A run of numbered source citations is easy to lose to link-density
// filtering. Require the preceding paragraph to end the selected story.
fn footnotes(e: ElementRef, text: &mut String) {
    let Some(anchor) = previous(e).filter(|a| a.value().name() == "p") else {
        return;
    };
    let end = normalize(&anchor.text().collect::<String>());
    if end.chars().nth(39).is_none()
        || text.rsplit("\n\n").next() != Some(end.as_str())
        || text.matches(&end).count() != 1
        || !editorial(e)
        || !safe(anchor)
    {
        return;
    }
    let mut notes = Vec::new();
    for p in e.next_siblings().filter_map(ElementRef::wrap) {
        if p.value().name() != "p"
            || !p
                .child_elements()
                .next()
                .is_some_and(|s| s.value().name() == "small")
        {
            break;
        }
        let line = normalize(&p.text().collect::<String>());
        if !line.starts_with(&format!("{}. ", notes.len() + 1))
            || !p
                .descendent_elements()
                .any(|a| a.value().name() == "a" && a.attr("href").is_some())
            || !editorial(p)
            || text.contains(&line)
        {
            return;
        }
        notes.push(line);
    }
    if notes.len() >= 2 {
        text.push_str("\n\nFootnotes\n\n");
        text.push_str(&notes.join("\n\n"));
    }
}

fn source_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && name.split_whitespace().count() <= 6
        && name.chars().next().is_some_and(char::is_uppercase)
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " .-&".contains(c))
}

fn citation_link(e: ElementRef) -> bool {
    e.value().name() == "a"
        && e.child_elements().next().is_none()
        && e.attr("href").is_some_and(|u| u.starts_with("https://"))
        && !line(e).is_empty()
}

fn published_source(e: ElementRef, first: &str) -> bool {
    // A bare dash can also introduce a ticker or a navigation label. Only
    // accept a wire signature at the end of the selected story.
    if matches!(first, "-ANI" | "-PTI" | "-AFP" | "-AP") {
        return e.child_elements().next().is_none()
            && next_element(e).is_none()
            && parent(e).is_some_and(|n| super::named(n, "entry-content"));
    }
    if let Some(agency) = first
        .strip_prefix("इनुपट- ")
        .or_else(|| first.strip_prefix("इनपुट- "))
    {
        return (2..=6).contains(&agency.len())
            && agency.bytes().all(|b| b.is_ascii_uppercase())
            && e.child_elements().map(|n| n.value().name()).eq(["strong"])
            && line(e) == first;
    }
    if let Some(agency) = first.strip_prefix("Źródło: ") {
        return source_name(agency)
            && e.child_elements().map(|n| n.value().name()).eq(["em"])
            && line(e) == first;
    }
    if let Some(name) = first.strip_prefix("Fonte: ") {
        return e.child_elements().next().is_none() && source_name(name);
    }
    if first.starts_with('[') && first.ends_with(" News]") {
        return e.child_elements().next().is_none() && source_name(&first[1..first.len() - 1]);
    }
    if first == "Assessoria de imprensa" {
        return e
            .child_elements()
            .next()
            .is_some_and(|n| n.value().name() == "b")
            && line(e) == first;
    }
    if first == "Fonte" || (first.starts_with("本文摘自") && first.ends_with('《')) {
        let mut children = e.child_elements();
        let Some(link) = children.next().filter(|a| citation_link(*a)) else {
            return false;
        };
        return children.next().is_none()
            && if first == "Fonte" {
                source_name(&line(link)) && line(e) == format!("Fonte {}", line(link))
            } else {
                line(e) == format!("{first}{}》", line(link))
            };
    }
    if first == "Fuentes:" {
        let mut children = e.child_elements();
        if !children
            .next()
            .is_some_and(|a| a.value().name() == "strong" && line(a) == first)
        {
            return false;
        }
        let mut links = Vec::new();
        for link in children {
            if !citation_link(link) || links.len() >= 8 {
                return false;
            }
            links.push(line(link));
        }
        return links.len() >= 2 && line(e) == format!("Fuentes: {}.", links.join("; "));
    }
    false
}

fn closing_credit(e: ElementRef) -> bool {
    let first = e.text().next().unwrap_or_default().trim();
    if first == "(" && e.child_elements().map(|n| n.value().name()).eq(["em"]) {
        return line(e)
            .strip_prefix("(With inputs from ")
            .and_then(|s| s.strip_suffix(')'))
            .is_some_and(source_name);
    }
    if first == "Fonte:"
        && e.descendent_elements()
            .map(|n| n.value().name())
            .eq(["p", "em", "a"])
    {
        let Some(link) = e.descendent_elements().last() else {
            return false;
        };
        let label = line(link);
        return citation_link(link)
            && line(e) == format!("Fonte: {label}")
            && label.len() <= 100
            && label
                .chars()
                .all(|c| c.is_alphabetic() || " -().".contains(c));
    }
    if let Some(name) = first.strip_prefix("Fuente: ") {
        return e.child_elements().map(|n| n.value().name()).eq(["sup"])
            && line(e) == first
            && source_name(name);
    }
    if first.strip_prefix("SOURCE ").is_some_and(source_name) && e.child_elements().next().is_none()
    {
        return true;
    }
    if published_source(e, first) {
        return true;
    }
    if first.starts_with("Πηγή ") {
        return e.child_elements().next().is_none() && first.len() <= 100;
    }
    if first == "Fuente:" && e.value().classes().any(|c| c.ends_with("_source")) {
        return e.child_elements().count() == 1
            && e.child_elements().any(|a| {
                a.value().name() == "strong"
                    && a.text().next().is_some_and(|s| {
                        s.starts_with("https://") && !s.contains(char::is_whitespace)
                    })
            });
    }
    if first == "記事ソース：" {
        return e.child_elements().next().is_some()
            && e.child_elements().all(|a| {
                a.value().name() == "a" && a.attr("href").is_some_and(|s| s.starts_with("https://"))
            });
    }
    // Plain data-provider initials below the speech reader's last paragraph.
    (4..=24).contains(&first.len())
        && e.parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.attr("id") == Some("tm-tts-content"))
        && next_element(e).is_none()
        && e.child_elements().next().is_none()
        && first.split_whitespace().count() == 2
        && first.chars().all(|c| c.is_uppercase() || c == ' ')
}

// The extractor may retain only the photographer. Pair that line with the
// preceding paragraph because several pictures can have the same credit.
fn inline_caption(photo: ElementRef, text: &mut String) {
    let Some(prev) = previous(photo).filter(|p| p.value().name() == "p" && editorial(*p)) else {
        return;
    };
    let mut children = photo.child_elements();
    let (Some(img), Some(caption), Some(credit), None) = (
        children.next(),
        children.next(),
        children.next(),
        children.next(),
    ) else {
        return;
    };
    if img.value().name() != "img"
        || !super::named(caption, "media-caption")
        || !super::named(credit, "media-photo-credit")
        || !editorial(photo)
    {
        return;
    }
    let para = normalize(&prev.text().collect::<String>());
    let caption = normalize(&caption.text().collect::<String>());
    let credit = normalize(&credit.text().collect::<String>());
    if para.len() >= 40
        && (8..=800).contains(&caption.len())
        && !credit.is_empty()
        && !text.contains(&caption)
    {
        if let Some(i) = selected(text, &format!("{para}\n\n{credit}")) {
            text.insert_str(i + para.len() + 2, &format!("{caption} "));
        }
    }
}

fn parent(e: ElementRef<'_>) -> Option<ElementRef<'_>> {
    e.parent().and_then(ElementRef::wrap)
}

fn line(e: ElementRef) -> String {
    normalize(&e.text().collect::<String>())
}

// An embed is a citation only inside the selected prose. A social-embed
// wrapper is sometimes used for sharing buttons, so check the status link,
// attribution and neighbouring prose before taking the quoted words.
fn cited_post(e: ElementRef, text: &mut String) {
    let mut children = e.child_elements();
    let (Some(p), Some(link), None) = (children.next(), children.next(), children.next()) else {
        return;
    };
    if p.value().name() != "p"
        || link.value().name() != "a"
        || !link.attr("href").is_some_and(|u| {
            (u.starts_with("https://x.com/") || u.starts_with("https://twitter.com/"))
                && u.contains("/status/")
        })
    {
        return;
    }
    let Some(wrapper) = e
        .ancestors()
        .filter_map(ElementRef::wrap)
        .take(3)
        .find(|a| super::named(*a, "social-embed") || super::named(*a, "fullCode"))
    else {
        return;
    };
    if !safe(wrapper)
        || wrapper.descendent_elements().any(|a| {
            a.value().name() == "a"
                && a != link
                && !a
                    .attr("href")
                    .is_some_and(|v| v.starts_with("https://t.co/"))
        })
        || !parent(wrapper)
            .is_some_and(|a| matches!(a.value().name(), "article" | "div" | "section"))
    {
        return;
    }
    let by = e
        .children()
        .filter_map(|n| n.value().as_text())
        .map(|t| t.trim())
        .collect::<String>();
    if !by.starts_with("— ") || !by.contains(" (@") || by.len() > 180 {
        return;
    }
    let mut quote = String::new();
    for node in p.descendants() {
        if let Some(t) = node.value().as_text() {
            quote.push_str(t);
        } else if ElementRef::wrap(node).is_some_and(|a| a.value().name() == "br") {
            quote.push(' ')
        }
    }
    let quote = normalize(&quote);
    if !(60..=1500).contains(&quote.len())
        || text.contains(&quote)
        || p.text()
            .any(|s| s.trim().len() >= 40 && text.contains(s.trim()))
    {
        return;
    }
    let credit = format!("{by} {}", line(link));
    // Some paragraph filters leave the status attribution alone. Reuse it
    // only where the full byline and date survived as a unique paragraph.
    if let Some(i) = selected(text, &credit) {
        text.insert_str(i, &format!("{quote} "));
        return;
    }
    if text.contains(&by) {
        return;
    }
    let post = format!("{quote} {credit}");
    for (neighbor, before) in [(previous(wrapper), false), (next_element(wrapper), true)] {
        let Some(anchor) = neighbor.filter(|a| a.value().name() == "p" && editorial(*a)) else {
            continue;
        };
        let para = line(anchor);
        if para.len() < 32 {
            continue;
        }
        if let Some(i) = selected(text, &para) {
            if before {
                text.insert_str(i, &format!("{post}\n\n"))
            } else {
                text.insert_str(i + para.len(), &format!("\n\n{post}"))
            }
            break;
        }
    }
}

// Match consecutive numbered chapters under one post. Restrict collection
// to text modules adjacent to their headings, skipping widgets and code.
fn chapters(post: ElementRef, text: &mut String) {
    let mut rows = Vec::new();
    let mut count = 0;
    for heading in post
        .descendent_elements()
        .filter(|a| a.value().name() == "h1" && a.attr("id").is_some())
    {
        let title = line(heading);
        if !title.starts_with(&format!("{}. ", count + 1)) || !editorial(heading) {
            return;
        }
        let Some(module) = parent(heading)
            .filter(|p| super::named(*p, "et_pb_text_inner"))
            .and_then(parent)
            .and_then(next_element)
            .filter(|p| super::named(*p, "et_pb_text"))
        else {
            break;
        };
        let Some(body) = module
            .child_elements()
            .find(|p| super::named(*p, "et_pb_text_inner"))
        else {
            return;
        };
        count += 1;
        rows.push(title);
        for p in body
            .child_elements()
            .filter(|p| matches!(p.value().name(), "p" | "blockquote" | "h2" | "ul"))
        {
            if !editorial(p) {
                continue;
            }
            if p.value().name() == "ul" {
                rows.extend(p.child_elements().map(line))
            } else {
                rows.push(line(p))
            }
        }
    }
    if count >= 3
        && text.len() > 160
        && rows.iter().any(|s| s.len() > 70 && text.starts_with(s))
        && rows
            .iter()
            .any(|s| s.len() > 70 && text.trim_end().ends_with(s))
    {
        rows.retain(|r| !r.is_empty());
        let full = rows.join("\n\n");
        if text
            .split("\n\n")
            .filter(|s| !s.is_empty())
            .all(|s| full.contains(s))
        {
            *text = full;
        }
    }
}

// A dated investment note can live in a separate section of a guide.
// Require a common group of jump-linked sections and a selected heading.
fn disclosure(note: ElementRef, text: &mut String) {
    let Some(body) = parent(note) else { return };
    let Some(header) = previous(body).filter(|h| {
        h.value().name() == "h2" && super::named(*h, "jumplink") && h.attr("id").is_some()
    }) else {
        return;
    };
    let Some(section) = parent(body).filter(|s| s.value().name() == "section" && editorial(*s))
    else {
        return;
    };
    let Some(wrapper) = parent(section).filter(|w| {
        w.value().name() == "div" && parent(*w).is_some_and(|g| g.value().name() == "div")
    }) else {
        return;
    };
    let Some(intro) = previous(note).filter(|p| p.value().name() == "p") else {
        return;
    };
    if body.child_elements().count() != 2
        || section
            .descendent_elements()
            .any(|a| a.value().name() == "a")
        || text.contains(&line(note))
    {
        return;
    }
    if wrapper
        .prev_siblings()
        .filter_map(ElementRef::wrap)
        .filter(|w| w.value().name() == "div")
        .flat_map(|w| w.child_elements())
        .filter(|b| b.value().name() == "div")
        .flat_map(|b| b.child_elements())
        .any(|h| {
            h.value().name() == "h2"
                && super::named(h, "jumplink")
                && editorial(h)
                && line(h).len() > 20
                && text.starts_with(&line(h))
        })
    {
        text.truncate(text.trim_end().len());
        text.push_str(&format!(
            "\n\n{}\n\n{}\n\n{}",
            line(header),
            line(intro),
            line(note)
        ));
    }
}

// WordPress puts sources either inside a figure or in the next paragraph.
// Match every cell in the table, as an isolated last value can repeat.
fn table_credit(figure: ElementRef, text: &mut String) {
    let Some(source) = figure
        .child_elements()
        .find(|n| n.value().name() == "figcaption")
        .or_else(|| {
            next_element(figure)
                .filter(|n| n.value().name() == "p" && super::named(*n, "wp-block-paragraph"))
        })
    else {
        return;
    };
    let credit = line(source);
    if !credit.starts_with("Source: ")
        || credit.len() > 240
        || !editorial(source)
        || !editorial(figure)
    {
        return;
    }
    let mut links = source
        .descendent_elements()
        .filter(|a| a.value().name() == "a")
        .peekable();
    if links.peek().is_none()
        || !links.all(|a| {
            a.attr("href")
                .is_some_and(|href| href.starts_with("https://"))
                && !line(a).is_empty()
        })
    {
        return;
    }
    let cells = figure
        .descendent_elements()
        .filter(|a| matches!(a.value().name(), "th" | "td"))
        .map(line)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    if cells.len() < 4 {
        return;
    }
    let table = cells.join(" ");
    if let Some(i) = selected(text, &table) {
        let pos = i + table.len();
        if !text[pos..].trim_start().starts_with(&credit) {
            text.insert_str(pos, &format!("\n\n{credit}"));
        }
    }
}

// The editor can split the Arabic word for sources across several spans.
fn closing_sources(editor: ElementRef, text: &mut String) {
    let Some(source) = editor
        .child_elements()
        .filter(|a| a.value().name() == "p")
        .last()
    else {
        return;
    };
    let credit = line(source);
    if !credit.starts_with("المصادر: ")
        || !credit.contains(" - ")
        || !editorial(source)
        || source
            .descendent_elements()
            .any(|a| a.value().name() == "a")
    {
        return;
    }
    let Some(p) = source
        .prev_siblings()
        .filter_map(ElementRef::wrap)
        .take(2)
        .find(|a| !line(*a).is_empty())
    else {
        return;
    };
    if text.ends_with(&line(p)) {
        attach(text, p, source, false)
    }
}

// The punctuation around the links distinguishes the source list from
// the related-story cards that often follow it.
fn parenthesized_sources(e: ElementRef) -> bool {
    let mut sources = Vec::new();
    for link in e.child_elements() {
        if sources.len() >= 6 || !citation_link(link) {
            return false;
        }
        sources.push(line(link));
    }
    !sources.is_empty() && line(e) == format!("（出典：{}）", sources.join("、"))
}

// A credited organization can sign a story in a sibling layout block.
// Bare initials are ambiguous, so require an independent author link.
fn signature(e: ElementRef, text: &mut String) {
    let value = line(e);
    if !editorial(e) {
        return;
    }
    let anchor = if e.value().name() == "p" {
        if !source_name(&value) || !value.ends_with(" Press") {
            return;
        }
        let Some(container) =
            parent(e).filter(|n| n.value().name() == "div" && n.child_elements().count() == 1)
        else {
            return;
        };
        previous(container).filter(|n| n.child_elements().map(|v| v.value().name()).eq(["p"]))
    } else {
        if !(2..=6).contains(&value.len())
            || !value.bytes().all(|b| b.is_ascii_uppercase())
            || next_element(e).is_some()
        {
            return;
        }
        let Some(owner) = e
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|n| n.value().name() == "article")
        else {
            return;
        };
        if !owner.descendent_elements().any(|n| {
            n.value().name() == "a"
                && n.attr("href")
                    .is_some_and(|h| h.split('/').any(|part| matches!(part, "autor" | "author")))
                && line(n) == value
                && editorial(n)
        }) {
            return;
        }
        previous(e).filter(|n| super::named(*n, "paragraph"))
    };
    let Some(anchor) = anchor else { return };
    let last = line(anchor);
    if last.len() >= 50
        && text.rsplit("\n\n").next() == Some(last.as_str())
        && !text.lines().any(|s| s == value)
        && editorial(anchor)
    {
        text.push_str("\n\n");
        text.push_str(&value);
    }
}

pub(super) fn restore(doc: &Html, text: &mut String) {
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
    {
        match e.value().name() {
            "p" if e.attr("class") == Some("loc")
                && e.child_elements().next().is_none()
                && editorial(e) =>
            {
                let place = line(e);
                if source_name(&place)
                    && doc.root_element().descendent_elements().any(|m| {
                        m.value().name() == "meta"
                            && m.attr("property") == Some("article:tag")
                            && m.attr("content") == Some(place.as_str())
                    })
                {
                    if let Some(anchor) = next_element(e).filter(|a| editorial(*a)) {
                        attach(text, anchor, e, true);
                    }
                }
            }
            "p" if e.text().next().is_some_and(|v| v.trim() == "（出典：")
                && parenthesized_sources(e)
                && editorial(e) =>
            {
                if let Some(anchor) = previous(e).filter(|a| editorial(*a)) {
                    attach(text, anchor, e, false);
                }
            }
            "figcaption"
                if e.child_elements().next().is_none()
                    && e.text()
                        .next()
                        .and_then(|t| t.trim().strip_prefix("Fonte: "))
                        .is_some_and(source_name) =>
            {
                if let Some(p) = parent(e)
                    .filter(|f| {
                        f.value().name() == "figure"
                            && f.child_elements()
                                .map(|n| n.value().name())
                                .eq(["img", "figcaption"])
                            && editorial(*f)
                    })
                    .and_then(previous)
                {
                    attach(text, p, e, false);
                }
            }
            "p" if e.text().next().is_some_and(|s| s.starts_with("来源："))
                && previous(e).is_none()
                && parent(e).is_some_and(|n| super::named(n, "main_content")) =>
            {
                let Some(by) = next_element(e).filter(|a| {
                    a.value().name() == "p"
                        && a.child_elements().next().is_none()
                        && line(*a).starts_with("文 | ")
                }) else {
                    continue;
                };
                let Some(anchor) = next_element(by).filter(|a| a.value().name() == "p") else {
                    continue;
                };
                if e.child_elements().map(|n| n.value().name()).eq(["strong"])
                    && e.descendent_elements()
                        .all(|a| matches!(a.value().name(), "p" | "strong"))
                    && line(e).chars().count() <= 40
                    && line(by).chars().count() <= 40
                    && editorial(e)
                    && editorial(by)
                    && editorial(anchor)
                    && selected(text, &line(anchor)) == Some(0)
                    && line(anchor).chars().nth(39).is_some()
                {
                    text.insert_str(0, &format!("{}\n\n{}\n\n", line(e), line(by)));
                }
            }
            "figure" if super::named(e, "wp-block-table") => table_credit(e, text),
            "div" if super::named(e, "ck-editor") => closing_sources(e, text),
            "div" if super::named(e, "et_pb_post_content") => chapters(e, text),
            "p" if e
                .text()
                .next()
                .is_some_and(|s| s.starts_with("Note: As of ")) =>
            {
                disclosure(e, text)
            }
            "blockquote"
                if super::named(e, "twitter-tweet")
                    && e.child_elements()
                        .last()
                        .is_some_and(|a| a.value().name() == "a") =>
            {
                cited_post(e, text)
            }
            "figcaption"
                if super::named(e, "PhotoCMS_Caption")
                    && e.text().any(|v| v.contains("Nguồn:")) =>
            {
                if let Some(p) = parent(e)
                    .filter(|f| f.value().name() == "figure" && editorial(*f))
                    .and_then(previous)
                {
                    attach(text, p, e, false);
                }
            }
            "figcaption" if e.attr("itemprop") == Some("caption") && editorial(e) => {
                if let Some(author) = next_element(e).filter(|a| {
                    a.value().name() == "figcaption"
                        && a.attr("itemprop") == Some("author")
                        && a.attr("data-byline-prefix").is_some()
                        && editorial(*a)
                }) {
                    if let Some(p) = e
                        .ancestors()
                        .filter_map(ElementRef::wrap)
                        .take(3)
                        .find(|f| f.value().name() == "figure")
                        .and_then(next_element)
                    {
                        attach(text, p, author, true);
                        attach(text, p, e, true);
                    }
                }
            }
            "p" if e.text().next() == Some("Footnotes") && e.text().nth(1).is_none() => {
                footnotes(e, text)
            }
            "p" if super::named(e, "shortcode-media") => inline_caption(e, text),
            "table" if super::named(e, "MASTERCMS_TPL_TABLE") && editorial(e) => {
                let Some(lead) = next_element(e).filter(|p| {
                    p.child_elements()
                        .next()
                        .is_some_and(|n| n.value().name() == "strong")
                }) else {
                    continue;
                };
                let mut cells = e.descendent_elements().filter(|n| n.value().name() == "td");
                if let (Some(image), Some(caption), None) =
                    (cells.next(), cells.next(), cells.next())
                {
                    if super::named(caption, "media-caption")
                        && image
                            .child_elements()
                            .any(|img| img.value().name() == "amp-img" && img.attr("src").is_some())
                    {
                        attach(text, lead, caption, true);
                    }
                }
            }
            "div" if e.attr("data-story-text") == Some("true") && editorial(e) => {
                let Some(source) = previous(e)
                    .filter(|n| n.value().name() == "time")
                    .and_then(previous)
                    .filter(|p| {
                        p.value().name() == "p"
                            && p.text().next().is_some_and(|s| s.trim() == "المصدر:")
                            && p.child_elements().next().is_none()
                            && editorial(*p)
                    })
                else {
                    continue;
                };
                let line = normalize(&source.text().collect::<String>());
                if previous(source).is_some_and(|n| n.value().name() == "h1")
                    && line.len() <= 200
                    && line != "المصدر:"
                    && text.len() >= 80
                    && *text == normalize(&e.text().collect::<String>())
                {
                    text.insert_str(0, &format!("{line}\n\n"));
                }
            }
            "div"
                if super::named(e, "source")
                    && e.child_elements().map(|n| n.value().name()).eq(["strong"])
                    && line(e).strip_prefix("Πηγή: ").is_some_and(source_name)
                    && editorial(e) =>
            {
                if let Some(a) = e
                    .prev_siblings()
                    .filter_map(ElementRef::wrap)
                    .take(2)
                    .find(|n| !line(*n).is_empty())
                {
                    if editorial(a) {
                        attach(text, a, e, false)
                    }
                }
            }
            "div"
                if super::named(e, "paragraph")
                    && e.child_elements().map(|n| n.value().name()).eq(["b"]) =>
            {
                signature(e, text)
            }
            "p" if e
                .first_child()
                .and_then(ElementRef::wrap)
                .is_some_and(|c| c.value().name() == "b")
                && e.descendent_elements()
                    .map(|n| n.value().name())
                    .eq(["p", "b", "i"]) =>
            {
                signature(e, text)
            }
            "p" if closing_credit(e) && editorial(e) => {
                let Some(anchor) =
                    e.prev_siblings()
                        .filter_map(ElementRef::wrap)
                        .take(6)
                        .find(|a| {
                            !(a.value().name() == "script"
                                || (a.value().name() == "div"
                                    && a.descendent_elements()
                                        .map(|n| n.value().name())
                                        .eq(["div", "p", "img"])
                                    && line(*a).is_empty())
                                || a.attr("data-ad-slot").is_some()
                                || (a.value().name() == "p"
                                    && a.text().all(|s| s.trim().is_empty())))
                        })
                else {
                    continue;
                };
                if !(anchor.value().name() == "p" || super::named(anchor, "article-body-content"))
                    || !editorial(anchor)
                {
                    continue;
                }
                let last = normalize(&anchor.text().collect::<String>());
                let line = normalize(&e.text().collect::<String>());
                if last.chars().nth(39).is_some()
                    && text.rsplit("\n\n").next() == Some(last.as_str())
                    && !text.contains(&line)
                    && (4..=600).contains(&line.len())
                {
                    text.push_str("\n\n");
                    text.push_str(&line);
                }
            }
            "div" if super::named(e, "author-section") && editorial(e) => {
                let Some(note) = next_element(e)
                    .filter(|n| super::named(*n, "article-note"))
                    .and_then(|n| n.child_elements().next())
                else {
                    continue;
                };
                let name = normalize(&e.text().collect::<String>());
                if name.ends_with("(1)")
                    && name.len() <= 100
                    && note.text().next().is_some_and(|s| s.starts_with("(1) "))
                {
                    attach(text, note, e, true);
                }
            }
            "div" if super::named(e, "Affiliate-Note") => {
                let Some(lead) = previous(e)
                    .and_then(|a| {
                        if a.value().name() == "aside" {
                            previous(a)
                        } else {
                            Some(a)
                        }
                    })
                    .filter(|n| super::named(*n, "Article-Description") && editorial(*n))
                else {
                    continue;
                };
                let Some(note) = e
                    .descendent_elements()
                    .find(|a| super::named(*a, "Html-Block") && editorial(*a))
                else {
                    continue;
                };
                let anchor = normalize(&lead.text().collect::<String>());
                let line = normalize(&note.text().collect::<String>());
                if anchor.len() >= 60
                    && line.len() <= 650
                    && line.contains("Affiliate-Links")
                    && line.contains("Provision")
                    && !text.contains("Affiliate-Links")
                {
                    if let Some(i) = selected(text, &anchor) {
                        text.insert_str(i + anchor.len(), &format!("\n\n{line}"));
                    }
                }
            }
            "figcaption" if super::named(e, "fig-caption") && editorial(e) => {
                let Some(wrapper) = e
                    .parent()
                    .and_then(ElementRef::wrap)
                    .filter(|n| n.value().name() == "figure")
                    .and_then(|n| n.parent())
                    .and_then(ElementRef::wrap)
                else {
                    continue;
                };
                let Some(lead) = next_element(wrapper)
                    .and_then(|n| {
                        n.child_elements()
                            .find(|a| super::named(*a, "newsPost_content"))
                    })
                    .and_then(|n| n.child_elements().next())
                else {
                    continue;
                };
                let line = normalize(&e.text().collect::<String>());
                if line.contains("ANTARA/")
                    && text.starts_with(&normalize(&lead.text().collect::<String>()))
                    && text
                        .split("\n\n")
                        .next()
                        .is_some_and(|s| s.contains("(ANTARA)"))
                {
                    attach(text, lead, e, true);
                }
            }
            "p" if super::named(e, "c-self-generated")
                && e.text().any(|t| t.contains("généré automatiquement"))
                && editorial(e) =>
            {
                if let Some(lead) = next_element(e)
                    .and_then(|n| n.child_elements().next())
                    .filter(|h| h.value().name() == "h1")
                    .and_then(next_element)
                {
                    if text.starts_with(&normalize(&lead.text().collect::<String>())) {
                        attach(text, lead, e, true);
                    }
                }
            }
            "div" if super::named(e, "news-source-header") && editorial(e) => {
                let Some(lead) = next_element(e).filter(|p| p.value().name() == "p" && safe(*p))
                else {
                    continue;
                };
                let anchor = normalize(&lead.text().collect::<String>());
                let lines = e
                    .child_elements()
                    .map(|l| normalize(&l.text().collect::<String>()))
                    .collect::<Vec<_>>();
                let line = lines.join(" ");
                if anchor.chars().nth(39).is_some()
                    && text.starts_with(&anchor)
                    && lines.iter().any(|l| l.starts_with("출처: "))
                    && lines.last().is_some_and(|l| l == "원문보기")
                    && line.len() <= 500
                    && !text.contains("출처: ")
                {
                    text.insert_str(0, &format!("{line}\n\n"));
                }
            }
            "blockquote" if super::named(e, "twitter-tweet") && editorial(e) => {
                let Some(by) = e
                    .child_elements()
                    .last()
                    .filter(|p| p.value().name() == "p")
                else {
                    continue;
                };
                let quote = normalize(e.text().next().unwrap_or_default());
                let line = normalize(&by.text().collect::<String>());
                if quote.len() >= 40
                    && line.starts_with("— ")
                    && line.contains(" (@")
                    && line.len() <= 250
                    && by.child_elements().any(|a| {
                        a.attr("href").is_some_and(|url| {
                            (url.starts_with("https://x.com/")
                                || url.starts_with("https://twitter.com/"))
                                && url.contains("/status/")
                        })
                    })
                    && !text.contains(&line)
                {
                    if let Some(i) = selected(text, &quote) {
                        text.insert_str(i + quote.len(), &format!(" {line}"));
                    }
                }
            }
            "figcaption"
                if e.text().next().is_some_and(|s| s.starts_with("Źródło: "))
                    && e.child_elements().next().is_none() =>
            {
                let Some(fig) = e
                    .parent()
                    .and_then(ElementRef::wrap)
                    .filter(|f| f.value().name() == "figure" && editorial(*f))
                else {
                    continue;
                };
                let mut rows = fig
                    .descendent_elements()
                    .filter(|p| p.value().name() == "p")
                    .map(|p| normalize(&p.text().collect::<String>()))
                    .filter(|s| !s.is_empty());
                // The same source can credit several charts. Match the last two
                // rows together so a shared total cannot place a credit twice.
                let Some(mut last) = rows.next() else {
                    continue;
                };
                let mut prior = String::new();
                for row in rows {
                    prior = std::mem::replace(&mut last, row);
                }
                if prior.is_empty() {
                    continue;
                }
                let end = format!("{prior}\n\n{last}");
                let line = normalize(&e.text().collect::<String>());
                if end.len() >= 16 && line.len() <= 300 {
                    if let Some(i) = selected(text, &end) {
                        let pos = i + end.len();
                        if !text[pos..].trim_start().starts_with(&line) {
                            text.insert_str(pos, &format!("\n\n{line}"));
                        }
                    }
                }
            }
            "p" if linked_credit(e)
                || (e
                    .text()
                    .next()
                    .is_some_and(|s| s.starts_with("Con información de "))
                    && e.descendent_elements()
                        .skip(1)
                        .all(|n| matches!(n.value().name(), "em" | "sub" | "strong"))
                    && editorial(e)) =>
            {
                if let Some(mut p) = previous(e) {
                    // An empty placement can separate the credit from its source.
                    if matches!(p.value().name(), "div" | "hr")
                        && p.text().all(|t| t.trim().is_empty())
                        && p.descendent_elements()
                            .skip(1)
                            .all(|c| c.value().name() == "div")
                    {
                        let Some(before) = previous(p) else { continue };
                        p = before;
                    }
                    attach(text, p, e, false);
                }
            }
            "figcaption"
                if e.text().any(|v| v.contains("(사진="))
                    && e.child_elements().next().is_none() =>
            {
                let Some(fig) = e.parent().and_then(ElementRef::wrap) else {
                    continue;
                };
                if fig.value().name() != "figure"
                    || !fig
                        .child_elements()
                        .any(|c| c.value().name() == "img" && !hidden_control(c))
                {
                    continue;
                }
                let following = next_element(fig).or_else(|| {
                    fig.parent()
                        .and_then(ElementRef::wrap)
                        .filter(|n| n.value().name() == "div" && n.child_elements().count() == 1)
                        .and_then(next_element)
                });
                if let Some(p) = following {
                    attach(text, p, e, true);
                }
            }
            "img"
                if e.attr("alt")
                    .is_some_and(|v| v.starts_with("Imagen principal de ")) =>
            {
                let Some(wrapper) = e.parent().and_then(ElementRef::wrap) else {
                    continue;
                };
                let Some(caption) = next_element(wrapper).filter(|c| {
                    c.value().name() == "div"
                        && c.child_elements().next().is_none()
                        && c.value().classes().any(|x| x == "text-xs")
                }) else {
                    continue;
                };
                let Some(lead) = wrapper
                    .prev_siblings()
                    .filter_map(ElementRef::wrap)
                    .take(2)
                    .find(|v| v.value().name() == "p")
                else {
                    continue;
                };
                if previous(lead)
                    .is_some_and(|h| h.value().name() == "h1" && e.attr("title") == h.text().next())
                    && safe(e)
                    && text.starts_with(&normalize(&lead.text().collect::<String>()))
                {
                    attach(text, lead, caption, false);
                }
            }

            "p" if e.text().next().is_some_and(|s| {
                (s.starts_with("（作者為") || s.starts_with("（文章来源：")) && s.ends_with('）')
            }) && e.child_elements().next().is_none() =>
            {
                if let Some(prev) = e.prev_siblings().find_map(ElementRef::wrap) {
                    let last = normalize(&prev.text().collect::<String>());
                    let author = normalize(&e.text().collect::<String>());
                    if last.chars().nth(39).is_some()
                        && text.ends_with(&last)
                        && !text.contains(&author)
                        && safe(e)
                    {
                        text.push_str("\n\n");
                        text.push_str(&author);
                    }
                }
            }
            "figcaption"
                if text.starts_with("By ") && e.text().any(|s| s.chars().nth(119).is_some()) =>
            {
                let line = normalize(&e.text().collect::<String>());
                let Some(fig) = e
                    .ancestors()
                    .take(4)
                    .filter_map(ElementRef::wrap)
                    .find(|n| n.value().name() == "figure")
                else {
                    continue;
                };
                if line.len() > 2048
                    || !line.contains(". ")
                    || !line.contains('/')
                    || !line.ends_with(')')
                    || text.contains(&line)
                    || !safe(e)
                    || !fig.descendants().filter_map(ElementRef::wrap).any(|i| {
                        i.value().name() == "img"
                            && i.attr("alt") == Some(&line)
                            && !hidden_control(i)
                    })
                {
                    continue;
                }
                if std::iter::once(fig)
                    .chain(fig.ancestors().take(4).filter_map(ElementRef::wrap))
                    .any(|a| {
                        a.next_siblings()
                            .take(6)
                            .filter_map(ElementRef::wrap)
                            .any(|n| {
                                n.text().take(4).any(|v| {
                                    v.starts_with("By ")
                                        && v.len() > 12
                                        && text.starts_with(v.trim())
                                })
                            })
                    })
                {
                    text.insert_str(0, &format!("{line}\n\n"));
                }
            }
            "li" | "p" => {
                let first = e.text().next().unwrap_or_default();
                let label = if first.starts_with("Special Conditions:") {
                    "Special Conditions:"
                } else {
                    first
                };
                if !matches!(
                    label,
                    "Telephone:" | "Email:" | "Special Conditions:" | "Enquiries/Contact Person:"
                ) {
                    continue;
                }
                let Some(parent) = e.parent().and_then(ElementRef::wrap) else {
                    continue;
                };
                if e.ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|a| super::id_or_class(a).any(|v| super::NOISE.is_match(v)))
                {
                    continue;
                }
                // A shared field label alone cannot identify the supplier.
                let legal = matches!(label, "Telephone:" | "Email:")
                    && parent.value().name() == "ul"
                    && parent.child_elements().any(|n| {
                        if n.text().next() != Some("Registration number:") || !safe(n) {
                            return false;
                        }
                        let registration = normalize(&n.text().collect::<String>());
                        registration.len() > "Registration number:".len()
                            && text.split("\n\n").any(|line| line == registration)
                    })
                    && text.contains("Legal name:");
                let bid = matches!(label, "Enquiries/Contact Person:" | "Special Conditions:")
                    && text.contains("Bid Description:")
                    && text.contains("Closing Date:")
                    && parent
                        .child_elements()
                        .any(|n| n.text().next() == Some("Opening Date:"));
                if (!legal && !bid) || !safe(e) || e.text().map(str::len).sum::<usize>() > 1024 {
                    continue;
                }
                let mut lines = vec![String::new()];
                for n in e.descendants() {
                    if n.value().as_element().is_some_and(|v| v.name() == "br") {
                        lines.push(String::new())
                    }
                    if let (Some(s), Some(line)) = (n.value().as_text(), lines.last_mut()) {
                        line.push_str(s)
                    }
                }
                let lines = lines
                    .iter()
                    .map(|s| normalize(s))
                    .filter(|s| !s.is_empty() && !text.contains(s))
                    .collect::<Vec<_>>();
                if lines.is_empty() {
                    continue;
                }
                let mut next = next_element(e);
                for _ in 0..3 {
                    if label == "Special Conditions:" {
                        break;
                    }
                    let Some(n) = next else { break };
                    next = next_element(n);
                    let anchor = if legal {
                        normalize(&n.text().collect::<String>())
                    } else {
                        normalize(n.text().next().unwrap_or_default())
                    };
                    if anchor.len() < 8 || !safe(n) {
                        continue;
                    }
                    let mut anchors = text.match_indices(&anchor).filter(|(idx, _)| {
                        (*idx == 0 || text[..*idx].ends_with("\n\n"))
                            && (!legal
                                || text[*idx + anchor.len()..].is_empty()
                                || text[*idx + anchor.len()..].starts_with("\n\n"))
                    });
                    if let (Some((idx, _)), None) = (anchors.next(), anchors.next()) {
                        text.insert_str(idx, &format!("{}\n\n", lines.join("\n\n")));
                        break;
                    }
                }
                if label == "Special Conditions:"
                    && e.prev_siblings()
                        .filter_map(ElementRef::wrap)
                        .find(|a| a.value().name() == "p")
                        .is_some_and(|p| {
                            p.text()
                                .next()
                                .is_some_and(|s| s.starts_with("Briefing Session:"))
                                && p.text().last().is_some_and(|v| text.ends_with(v.trim()))
                        })
                {
                    text.push_str(&format!("\n\n{}", lines.join("\n\n")));
                }
            }
            _ => {}
        }
    }
}

// A curated briefing may end in linked bullet lists under several subject
// headings. Require all of those headings, in order, at the end of the
// selected text. A detached list of recommended stories cannot opt itself in.
pub(super) fn briefing(doc: &Html, text: &mut String) {
    let mut candidates = doc
        .root_element()
        .descendent_elements()
        .filter(|n| super::article_body(*n));
    let Some(body) = candidates.next() else {
        return;
    };
    if candidates.next().is_some() {
        return;
    }
    let mut headings = Vec::new();
    let mut lines = Vec::new();
    let mut count = 0;
    for p in body.child_elements().filter(|p| p.value().name() == "p") {
        if super::named(p, "pSubTitle") && p.child_elements().next().is_none() {
            if (!headings.is_empty() && count < 2) || !safe(p) {
                return;
            }
            let label = normalize(&p.text().collect::<String>());
            if label.is_empty() || headings.contains(&label) {
                return;
            }
            headings.push(label.clone());
            lines.push(label);
            count = 0;
        } else if !headings.is_empty() && super::named(p, "pBody") {
            let mut children = p.child_elements();
            let Some(a) = children.next() else { return };
            if a.value().name() != "a"
                || a.attr("href").is_none()
                || a.child_elements().next().is_some()
                || a.attr("rel").is_some_and(|r| {
                    r.split_ascii_whitespace()
                        .any(|s| s.eq_ignore_ascii_case("sponsored"))
                })
                || children.next().is_some()
                || !safe(p)
            {
                return;
            }
            let line = normalize(&p.text().collect::<String>());
            if line.strip_prefix("* ") != Some(normalize(&a.text().collect::<String>()).as_str()) {
                return;
            }
            lines.push(line);
            count += 1;
        } else if !headings.is_empty() {
            break;
        }
    }
    if headings.len() >= 2 && count >= 2 {
        if let Some(prefix) = text
            .strip_suffix(&headings.join("\n\n"))
            .filter(|s| s.ends_with("\n\n"))
        {
            text.replace_range(prefix.len().., &lines.join("\n\n"));
        }
    }
}

#[cfg(test)]
mod source_context_tests {
    use super::*;

    #[test]
    fn empty_byline_icon_still_obeys_access_and_sponsorship() {
        for (attrs, allowed) in [
            ("", true),
            ("class='report-locked'", false),
            ("rel='sponsored'", false),
            ("class='members-only'", false),
        ] {
            let doc = Html::parse_document(&format!(
                "<p>By A. Editor<i aria-hidden='true' {attrs}></i></p>"
            ));
            let p = doc
                .root_element()
                .descendent_elements()
                .find(|e| e.value().name() == "p")
                .unwrap();
            assert_eq!(safe(p), allowed, "{attrs}");
        }
    }

    #[test]
    fn dated_note_belongs_to_the_same_guide() {
        let heading = "How the local exchange determines prices";
        let article = format!("<div><div><h2 class='jumplink'>{heading}</h2></div></div>");
        let note = "<div><section><h2 class='jumplink' id='fund'>Fund</h2><div><p>Fund details</p><p>Note: As of December, purchases are suspended.</p></div></section></div>";
        for (gap, attached) in [("", true), ("</div><div>", false)] {
            let doc = Html::parse_document(&format!("<div>{article}{gap}{note}</div>"));
            let mut text = heading.to_owned();
            restore(&doc, &mut text);
            assert_eq!(
                text.contains(
                    "Fund\n\nFund details\n\nNote: As of December, purchases are suspended."
                ),
                attached
            );
        }
    }

    #[test]
    fn chapters_require_a_complete_match_for_the_selected_text() {
        let prose="The national bank has issued a new report on the progress of the digital transformation programme. ".repeat(2);
        let mut html = String::from("<div class='et_pb_post_content'>");
        for n in 1..=3 {
            html.push_str(&format!("<div><div class='et_pb_text_inner'><h1 id='chapter-{n}'>{n}. Programme</h1></div></div><div class='et_pb_text'><div class='et_pb_text_inner'><p>{prose}{n}</p><p hidden>Hidden text</p></div></div>"));
        }
        let doc = Html::parse_document(&html);
        let mut text = normalize(&format!("{prose}2"));
        restore(&doc, &mut text);
        assert!(text.starts_with("1. Programme"));
        assert!(text.ends_with("programme. 3"));
        assert!(!text.contains("Hidden text"));
        let mut other = format!("{prose}other article");
        restore(&doc, &mut other);
        assert_eq!(other, format!("{prose}other article"));
    }
}

#[cfg(test)]
mod credit_tests {
    use super::*;
    #[test]
    fn keeps_a_single_existing_attribution() {
        let quote = "More than forty local councils will be eligible for the new grants.";
        let by = "— Office (@town) May 2";
        let doc=Html::parse_document(&format!("<article><figure class='fullCode'><div><div><blockquote class='twitter-tweet'><p>{quote}<br><br>Funding starts in April.</p>— Office (@town) <a href='https://x.com/town/status/123'>May 2</a></blockquote></div></div></figure></article>"));
        let mut text = format!("The council voted.\n\n{by}\n\nNew funding");
        restore(&doc, &mut text);
        restore(&doc, &mut text);
        assert_eq!(
            text,
            format!("The council voted.\n\n{quote} Funding starts in April. {by}\n\nNew funding")
        );
    }

    #[test]
    fn source_follows_its_selected_table() {
        let credit = "Source: <a href='https://example.org'>Archives</a>";
        for markup in [
            format!("<figcaption>{credit}</figcaption></figure>"),
            format!("</figure><p class='wp-block-paragraph'>{credit}</p>"),
        ] {
            let html=format!("<figure class='wp-block-table'><table><tr><td>Year</td><td>Amount</td></tr><tr><td>2026</td><td>200</td></tr></table>{markup}");
            let mut text = "Year Amount 2026 200".to_owned();
            restore(
                &Html::parse_document(&html.replace("<a ", "<a rel='sponsored' ")),
                &mut text,
            );
            assert_eq!(text, "Year Amount 2026 200");
            restore(&Html::parse_document(&html), &mut text);
            assert_eq!(text, "Year Amount 2026 200\n\nSource: Archives");
        }
    }

    #[test]
    fn split_source_label_at_end_of_article() {
        let prose = "This is the end of the detailed analysis of the market.";
        let doc=Html::parse_document(&format!("<div class='ck-editor'><p>{prose}</p><p>&nbsp;</p><p><strong>المص</strong><strong>ادر: أرقام - مورنينيج ستار</strong></p></div>"));
        let mut text = prose.to_owned();
        restore(&doc, &mut text);
        assert_eq!(text, format!("{prose}\n\nالمصادر: أرقام - مورنينيج ستار"));
    }
}
