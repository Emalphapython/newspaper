//! Reconnect detached introductions to the report they precede.
use super::{
    access_marker, hidden, hidden_control, named, next_element, normalize, visible_heading,
};
use scraper::ElementRef;
use std::collections::HashSet;

fn prose(e: ElementRef, segments: &HashSet<&str>) -> Option<String> {
    checked_prose(e, segments, 60)
}

fn checked_prose(e: ElementRef, segments: &HashSet<&str>, minimum: usize) -> Option<String> {
    context_prose(e, segments, minimum, false)
}

fn context_prose(
    e: ElementRef,
    segments: &HashSet<&str>,
    minimum: usize,
    inline: bool,
) -> Option<String> {
    let blocked = |n: ElementRef| {
        (inline && (super::unrelated_detail(n) || named(n, "promo")))
            || (hidden_control(n)
                && !(n.attr("hidden").is_some()
                    && n.attr("id").is_some_and(|id| segments.contains(id))
                    && n.attr("inert").is_none()
                    && !n.attr("style").is_some_and(super::inline_hidden_style)))
            || access_marker(n)
            || super::id_or_class(n)
                .flat_map(str::split_ascii_whitespace)
                .any(|v| {
                    !(n.value().name() == "body" && v == "has-paywall")
                        && super::RESTRICTED.is_match(v)
                })
            || hidden(n, true, segments, false, false)
            || (n.value().name() == "a" && !inline)
            || matches!(n.value().name(), "aside" | "footer" | "form")
    };
    if std::iter::once(e)
        .chain(e.ancestors().filter_map(ElementRef::wrap))
        .any(blocked)
        || e.descendants()
            .skip(1)
            .filter_map(ElementRef::wrap)
            .any(|n| {
                blocked(n)
                    || !(matches!(
                        n.value().name(),
                        "p" | "strong" | "em" | "b" | "span" | "font" | "i"
                    ) || inline && matches!(n.value().name(), "a" | "br" | "small")
                        || e.value().name() == "h1" && n.value().name() == "img")
            })
    {
        return None;
    }
    let t = if e.child_elements().any(|n| n.value().name() == "p") {
        if e.children()
            .any(|n| n.value().as_text().is_some_and(|t| !t.trim().is_empty()))
            || e.child_elements().any(|n| n.value().name() != "p")
        {
            return None;
        }
        e.child_elements()
            .map(|n| visible_heading(n, segments))
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        visible_heading(e, segments)
    };
    (t.chars().nth(minimum - 1).is_some() && t.len() < 3000).then_some(t)
}

// A standfirst can sit outside the article. Anchor it to both the visible
// headline and the first two selected paragraphs before restoring it.
fn detached_lead(
    h: ElementRef,
    title: &str,
    text: &str,
    segments: &HashSet<&str>,
    page: &super::layout_recovery::Page<'_>,
) -> Option<String> {
    let url = page.url;
    let parent = h.parent().and_then(ElementRef::wrap)?;
    let mut lead = next_element(h)?;
    if lead.value().name() == "time" && lead.attr("datetime").is_some() {
        lead = next_element(lead)?;
    }
    if lead.value().name() != "div" || parent.child_elements().next()? != h {
        return None;
    }
    let intro = parent.value().name() == "div" && named(lead, "intro");
    let body = if (intro || parent.value().name() == "header") && next_element(lead).is_none() {
        next_element(parent)?
    } else if parent.value().name() == "main"
        && named(lead, "standfirst")
        && lead.child_elements().map(|n| n.value().name()).eq(["p"])
    {
        next_element(lead)?
    } else {
        return None;
    };
    let main = body.parent().and_then(ElementRef::wrap)?;
    let following = next_element(body);
    if main.value().name() != "main"
        || parent != main && main.child_elements().next()? != parent
        || body.value().name() != "article"
        || following.is_some_and(|n| n.value().name() != "aside" || next_element(n).is_some())
        || [main, parent].iter().any(|n| {
            n.children()
                .any(|c| c.value().as_text().is_some_and(|s| !s.trim().is_empty()))
        })
    {
        return None;
    }
    let mut paragraphs = body.child_elements();
    let mut selected = text.split("\n\n");
    for p in [paragraphs.next()?, paragraphs.next()?] {
        if p.value().name() != "p" || context_line(p, segments, 24)? != selected.next()? {
            return None;
        }
    }
    let after_opening = paragraphs.next().or(following);
    let line = checked_prose(lead, segments, 40)?;
    if !line.ends_with(super::SENTENCE_ENDS)
        || line.ends_with("...")
        || main
            .ancestors()
            .chain(main.descendants())
            .filter_map(ElementRef::wrap)
            .take_while(|n| Some(*n) != after_opening)
            .any(|n| {
                super::owner_layout::uncertain_source(n, url)
                    || super::owner_layout::comment_markup(n)
                    || n.attr("data-story-url").is_some_and(|v| v != url)
                    || n.attr("data-author").is_some()
            })
    {
        return None;
    }
    let root = page.doc.root_element();
    let heading = checked_prose(h, segments, 6)?;
    let matches_title = |name: &str| page.matches_heading(&heading, name);
    if !matches_title(title)
        || intro
            && !super::layout_recovery::on_topic(
                &super::title_key(&heading),
                &super::title_key(&line),
                true,
            )
        || super::embedded::conflicting_url(root, url)
        || !page.permits_recovery()
    {
        return None;
    }
    // An unmarked header needs independent confirmation. A marked intro
    // can instead corroborate the headline in the visible opening itself.
    if !page.agrees("og:title", false, matches_title)
        || !page.agrees("og:description", parent.value().name() == "header", |s| {
            s == line
        })
    {
        return None;
    }
    Some(line)
}

pub(super) fn calendar_date(value: &str) -> Option<chrono::NaiveDate> {
    if value.len() != 10 {
        return None;
    }
    ["%d/%m/%Y", "%Y-%m-%d", "%d.%m.%Y"]
        .iter()
        .find_map(|f| chrono::NaiveDate::parse_from_str(value, f).ok())
}

// A date and a linked venue can score as navigation. Restore only the
// visible facts immediately above the selected event description. The
// event record corroborates their owner, never supplies article text.
fn event_details(
    heading: ElementRef,
    title: &str,
    text: &str,
    segments: &HashSet<&str>,
    page: &super::layout_recovery::Page<'_>,
) -> Option<String> {
    use crate::{embedded, owner_layout};
    let date = next_element(heading).filter(|n| n.value().name() == "p")?;
    let venue = next_element(date)?;
    let admission = next_element(venue)?;
    let body = next_element(admission)?;
    let facts = [date, venue, admission];
    if !matches!(body.value().name(), "div" | "section")
        || !text.contains("\n\n")
        || facts.iter().any(|p| p.value().name() != "p")
        || [date, admission].iter().any(|p| {
            p.child_elements().any(|n| {
                !matches!(n.value().name(), "i" | "span") || n.text().any(|s| !s.trim().is_empty())
            })
        })
    {
        return None;
    }
    let link = venue.child_elements().find(|n| n.value().name() == "a")?;
    let owner = page.url;
    let url = url::Url::parse(owner).ok()?;
    let disputed = |n| owner_layout::disputed_report(n, owner);
    if heading
        .ancestors()
        .chain(heading.descendants())
        .chain(facts.iter().flat_map(|n| n.descendants()))
        .filter_map(ElementRef::wrap)
        .any(disputed)
        || disputed(body)
        || !page.agrees("og:url", true, |v| v == owner)
        || embedded::conflicting_url(page.doc.root_element(), owner)
        || !page.permits_recovery()
    {
        return None;
    }
    let name = checked_prose(heading, segments, 6)?;
    if !title.contains(&name) || !page.agrees("og:title", true, |title| title.contains(&name)) {
        return None;
    }
    let when = checked_prose(date, segments, 8)?;
    let place = context_prose(venue, segments, 4, true)?;
    let fee = checked_prose(admission, segments, 2)?;
    if when.len() > 64
        || place.len() > 200
        || fee.len() > 120
        || !place.starts_with(&visible_heading(link, segments))
    {
        return None;
    }
    let mut selected = text.split("\n\n");
    for p in body.child_elements().filter(|p| p.value().name() == "p") {
        if p.descendants().filter_map(ElementRef::wrap).any(disputed)
            || context_line(p, segments, 12)? != selected.next()?
        {
            return None;
        }
    }
    if selected.next().is_some() {
        return None;
    }
    let event = event_record(page.doc)?;
    let entity = &event["mainEntityOfPage"];
    let start = chrono::DateTime::parse_from_rfc3339(event["startDate"].as_str()?).ok()?;
    let description = event["description"].as_str()?;
    if event["name"] != name
        || event["url"] != owner
        || event.get("canonicalUrl").is_some_and(|v| v != owner)
        || event.get("eventStatus").is_some_and(|v| {
            v.as_str()
                .is_none_or(|s| s.rsplit('/').next() != Some("EventScheduled"))
        })
        || entity["@id"] != owner
        || entity.get("url").is_some_and(|s| s != owner)
        || embedded::disputed_state_with(entity, &["isMembersOnly"])
        || event["location"]["name"] != visible_heading(link, segments)
        || event["location"]["url"] != url.join(link.attr("href")?).ok()?.as_str()
        || calendar_date(when.split_whitespace().next_back()?)? != start.date_naive()
        || description.contains('<')
    {
        return None;
    }
    let decoded = scraper::Html::parse_fragment(description)
        .root_element()
        .text()
        .collect::<String>();
    (normalize(&decoded) == normalize(text)).then(|| format!("{when}\n\n{place}\n\n{fee}\n\n"))
}

// A breadcrumb does not identify a second story. A second event,
// article or unrecognized record makes ownership uncertain.
pub(super) fn event_record(doc: &scraper::Html) -> Option<serde_json::Value> {
    use crate::embedded;
    let mut found = None;
    for script in doc
        .root_element()
        .descendent_elements()
        .filter(|s| embedded::structured_script(*s))
    {
        let data: serde_json::Value =
            serde_json::from_str(script.text().next().filter(|s| s.len() <= 262144)?).ok()?;
        let items = match data {
            serde_json::Value::Array(items) => items,
            item => vec![item],
        };
        for item in items {
            if item["@type"] == "BreadcrumbList" {
                continue;
            }
            if found.is_some()
                || !item["@type"].as_str()?.ends_with("Event")
                || script.parent().and_then(ElementRef::wrap)?.value().name() != "head"
            {
                return None;
            }
            found = Some(item);
        }
    }
    found
}

pub(super) fn restore(
    headings: &[ElementRef],
    summaries: &[ElementRef],
    desc: Option<&str>,
    title: &str,
    text: &mut String,
    segments: &HashSet<&str>,
    page: &super::layout_recovery::Page<'_>,
) {
    if text.is_empty() {
        return;
    }
    if let [h] = headings {
        if let Some(facts) = event_details(*h, title, text, segments, page) {
            text.insert_str(0, &facts);
            return;
        }
    }
    if let Some((offset, lead)) = opening(headings, desc, text, segments) {
        if !text.contains(&lead) {
            text.insert_str(offset, &format!("{lead}\n\n"));
        }
        return;
    }
    if let ([h], Some(description)) = (headings, desc) {
        if let Some(lead) = topic(*h, description, text, segments) {
            text.insert_str(0, &format!("{lead}\n\n"));
            return;
        }
    }
    // A detached summary can belong to a related story. Require both the
    // publisher description and the opening of the selected report next to it.
    let detached = match (headings, summaries, desc) {
        ([_], [p], Some(d)) if p.value().name() == "aside" => {
            // A text-only lead can sit directly before unwrapped report text.
            p.next_sibling()
                .and_then(|n| n.value().as_text())
                .filter(|t| text.starts_with(t.trim()))
                .filter(|_| {
                    p.child_elements().next().is_none()
                        && !hidden_control(*p)
                        && !access_marker(*p)
                        && !super::id_or_class(*p).any(|s| super::RESTRICTED.is_match(s))
                        && p.ancestors()
                            .filter_map(ElementRef::wrap)
                            .all(|n| !hidden(n, true, segments, false, false) && !access_marker(n))
                })
                .map(|_| visible_heading(*p, segments))
                .filter(|s| {
                    s.chars().nth(79).is_some() && *s == normalize(&d.replace("#039;", "'"))
                })
        }
        ([_], [p], Some(d)) => prose(*p, segments).filter(|s| {
            *s == normalize(d)
                && p.next_siblings()
                    .filter_map(ElementRef::wrap)
                    .take(4)
                    .filter(|e| e.value().name() == "article" || named(*e, "articlecontent"))
                    .any(|e| {
                        e.text().take(128).any(|line| {
                            let line = line.trim();
                            line.chars().nth(31).is_some() && text.trim_start().starts_with(line)
                        })
                    })
        }),
        ([h], [], _) => detached_lead(*h, title, text, segments, page),
        _ => None,
    };
    let lead = match headings {
        _ if detached.is_some() => detached,
        [_, second]
            if second
                .child_elements()
                .next()
                .is_some_and(|n| n.value().name() == "span")
                && next_element(*second).is_some_and(|n| {
                    let line = visible_heading(n, segments);
                    n.value().name() == "p" && !line.is_empty() && text.starts_with(&line)
                }) =>
        {
            prose(*second, segments).filter(|s| {
                desc.is_some_and(|d| d.chars().nth(79).is_some() && s.starts_with(&normalize(d)))
            })
        }
        [h] => {
            let Some(parent) = h.parent().and_then(ElementRef::wrap) else {
                return;
            };
            let in_header = parent.value().name() == "header";
            let candidate = h
                .next_siblings()
                .filter_map(ElementRef::wrap)
                .take(4)
                .enumerate()
                .find_map(|(idx, p)| {
                    ((idx == 0
                        && p.value().name() == "p"
                        && (in_header || named(p, "subtitle") || named(p, "chapo-article")))
                        || (p.value().name() == "div"
                            && (matches!(p.attr("class"), Some("desc" | "kopf"))
                                || idx == 0
                                    && p.value()
                                        .classes()
                                        .any(|s| s.rsplit(['-', '_']).next() == Some("subtitle")))))
                    .then_some(p)
                });
            let candidate = candidate.or_else(|| {
                if !named(parent, "title") {
                    return None;
                }
                let header = parent
                    .ancestors()
                    .take(3)
                    .filter_map(ElementRef::wrap)
                    .find(|n| n.value().name() == "header")?;
                let body = header
                    .next_siblings()
                    .filter_map(ElementRef::wrap)
                    .take(3)
                    .find(|n| named(*n, "article-body"))?;
                body.descendants()
                    .filter_map(ElementRef::wrap)
                    .take(12)
                    .find(|n| n.value().name() == "div" && named(*n, "kopf"))
            });
            let Some(p) = candidate else { return };
            let Some(scope) = h
                .ancestors()
                .filter_map(ElementRef::wrap)
                .find(|n| matches!(n.value().name(), "article" | "main"))
            else {
                return;
            };
            prose(p, segments).filter(|s| {
                // The publisher may use a shorter search snippet than the
                // visible deck. Require an explicit subtitle directly after
                // the unique headline, with the body in the same story.
                let confirmed = if in_header
                    && named(p, "article-subtitle")
                    && !desc.is_some_and(|d| *s == normalize(d))
                {
                    let mut stories = scope
                        .descendent_elements()
                        .filter(|n| n.value().name() == "article");
                    let related = stories.next().is_some_and(|a| {
                        a.attr("data-article-id").is_some() || stories.next().is_some()
                    });
                    next_element(*h) == Some(p)
                        && !related
                        && !title.is_empty()
                        && super::title_key(&visible_heading(*h, segments))
                            == super::title_key(title)
                        && ![p, *h, parent, scope]
                            .into_iter()
                            .any(|node| super::embedded::conflicting_attributes(node, ""))
                } else if named(p, "chapo-article") {
                    scope.child_elements().any(|q| {
                        q.id() != p.id()
                            && named(q, "chapo-article")
                            && prose(q, segments).as_ref() == Some(s)
                    })
                } else {
                    desc.is_some_and(|d| {
                        let d = normalize(d);
                        *s == d
                            || named(p, "kopf")
                                && s.chars()
                                    .zip(d.chars())
                                    .take_while(|(a, b)| a == b)
                                    .nth(59)
                                    .is_some()
                    })
                };
                confirmed
                    && scope
                        .descendants()
                        .skip(1)
                        .filter_map(ElementRef::wrap)
                        .any(|n| {
                            n.value().name() == "p"
                                && n.text().any(|v| {
                                    v.trim().chars().nth(30).is_some() && text.contains(v.trim())
                                })
                        })
            })
        }
        _ => None,
    };
    if let Some(lead) = lead {
        // An automatic excerpt may span paragraph breaks or stop mid-word.
        // Compare without its truncation marker, preserving the actual body.
        let prefix = lead.trim_end_matches(['.', '…', '[', ']', ' ']);
        if prefix.is_empty() || text.contains(prefix) || normalize(text).contains(prefix) {
            return;
        }
        if let Some(first) = text
            .split("\n\n")
            .next()
            .filter(|s| s.chars().nth(39).is_some())
        {
            if lead.strip_prefix(first).is_some_and(|s| s.starts_with(' ')) {
                return;
            }
        }
        text.insert_str(0, &format!("{lead}\n\n"));
    }
}

// A topic line and a deck on opposite sides of the same heading.
fn topic(h: ElementRef, d: &str, text: &str, segments: &HashSet<&str>) -> Option<String> {
    let header = h.parent().and_then(ElementRef::wrap)?;
    let topic = header.prev_siblings().find_map(ElementRef::wrap)?;
    if !named(topic, "news_rutitr") {
        return None;
    }
    let sub = next_element(header)?.child_elements().next()?;
    if sub.attr("itemprop") != Some("description") {
        return None;
    }
    let deck = prose(sub, segments)?;
    let prefix = d.trim_end_matches(['.', '…']);
    let topic = checked_prose(topic, segments, 30)?;
    if prefix.chars().nth(49).is_none() || !deck.starts_with(prefix) || text.contains(&topic) {
        return None;
    }
    if text.starts_with(&deck) {
        return Some(topic);
    }
    let body = header
        .next_siblings()
        .filter_map(ElementRef::wrap)
        .take(4)
        .find(|e| named(*e, "body"))?;
    if !body.child_elements().take(10).any(|p| {
        let first = visible_heading(p, segments);
        first.chars().nth(40).is_some() && text.starts_with(&first)
    }) {
        return None;
    }
    Some(format!("{topic}\n\n{deck}"))
}

// Inline placements can divide a long report into multiple editorial panels.
pub(super) fn panels(doc: &scraper::Html, text: &str) -> Option<String> {
    let root = doc.root_element();
    let desc = super::open_graph(root, "og:description")?.trim_end_matches(['.', '…']);
    desc.chars().nth(79)?;
    let mut lines = vec![];
    let mut owner = None;
    let empty = HashSet::new();
    let blocked = |e: ElementRef| {
        hidden_control(e)
            || access_marker(e)
            || super::id_or_class(e).any(|s| super::RESTRICTED.is_match(s))
            || e.value()
                .classes()
                .any(|c| matches!(c, "advertisement" | "related" | "ad" | "promo"))
    };
    for panel in root.descendants().filter_map(ElementRef::wrap).filter(|n| {
        n.attr("data-glossary-root").is_some()
            && named(*n, "prose")
            && n.child_elements().next().is_some()
    }) {
        let main = panel
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|n| matches!(n.value().name(), "article" | "main"))?;
        if owner.replace(main.id()).is_some_and(|id| id != main.id())
            || std::iter::once(panel)
                .chain(panel.ancestors().filter_map(ElementRef::wrap))
                .any(|e| {
                    hidden(e, true, &empty, false, false)
                        || blocked(e)
                        || matches!(e.value().name(), "aside" | "footer")
                })
        {
            return None;
        }
        for p in panel.child_elements() {
            if p.value().name() != "p"
                || p.descendants().filter_map(ElementRef::wrap).any(|n| {
                    blocked(n)
                        || !(matches!(n.value().name(), "p" | "a" | "span" | "strong" | "em")
                            || n.value().name() == "button" && named(n, "glossary-trigger"))
                })
            {
                return None;
            }
            let line = normalize(&p.text().collect::<String>());
            if !line.is_empty() {
                lines.push(line)
            }
        }
    }
    let story = lines.join("\n\n");
    (story.len() > text.len()
        && story.starts_with(desc)
        && story.contains(text)
        && text.chars().nth(79).is_some())
    .then_some(story)
}

// Anchor the opening to the selected paragraphs. A second H1 alone may
// start an unrelated story, so require body markup and a matching neighbour.
fn opening(
    headings: &[ElementRef],
    desc: Option<&str>,
    text: &str,
    segments: &HashSet<&str>,
) -> Option<(usize, String)> {
    let mut lines = text.split("\n\n");
    let first = lines.next()?;
    match headings {
        [_, h] => {
            let scope = h.parent().and_then(ElementRef::wrap)?;
            if !super::has_itemprop(scope, "articleBody")
                && !super::id_or_class(scope).any(|s| {
                    s.split_ascii_whitespace()
                        .any(|c| c.starts_with("hentry-content-"))
                })
            {
                return None;
            }
            let lead = checked_prose(*h, segments, 150)?;
            let following = next_element(*h)?;
            let anchor = visible_heading(following, segments);
            if anchor.chars().nth(49).is_none() || !matches!(following.value().name(), "p" | "div")
            {
                return None;
            }
            if first == anchor {
                return Some((0, lead));
            }
            if first == normalize(desc?) && lines.next()? == anchor {
                return Some((first.len() + 2, lead));
            }
            None
        }
        [h] => {
            let deck = next_element(*h)?;
            if deck.value().name() != "p" {
                return None;
            }
            if named(deck, "h4")
                && deck.child_elements().any(|e| e.value().name() == "em")
                && first.chars().nth(59).is_some()
                && normalize(desc?).starts_with(first)
            {
                return Some((0, prose(deck, segments)?));
            }
            // Summary and first body paragraph can describe the same event in
            // different words. Preserve both when their opening labels match.
            if !super::id_or_class(deck).any(|s| s.ends_with("-summary"))
                || first != prose(deck, segments)?
            {
                return None;
            }
            let scope = deck.parent().and_then(ElementRef::wrap)?;
            if scope.value().name() != "article" {
                return None;
            }
            let body = scope.child_elements().find(|e| {
                super::id_or_class(*e)
                    .any(|v| v.split_ascii_whitespace().any(|c| c.ends_with("-body")))
            })?;
            let mut nodes = body.descendants().filter_map(ElementRef::wrap);
            let p = nodes.find(|n| n.value().name() == "p")?;
            let lead = prose(p, segments)?;
            // A repeated, emphasized news prefix ties the report to its
            // summary even when an intervening market widget is discarded.
            let label = p.child_elements().next()?;
            let prefix = visible_heading(label, segments);
            (label.value().name() == "strong"
                && prefix.ends_with(':')
                && prefix.chars().nth(11).is_some()
                && first.starts_with(&prefix)
                && lead.starts_with(&prefix)
                && lines.next().is_some())
            .then_some((first.len() + 2, lead))
        }
        _ => None,
    }
}

// A portrait can split an interview question from the answers in the
// same paragraph component. Only restore an intact text field.
pub(super) fn answers(questions: &[ElementRef], text: &mut String, segments: &HashSet<&str>) {
    for h in questions {
        let question = visible_heading(*h, segments);
        if question.chars().nth(29).is_none() || !question.ends_with('?') {
            continue;
        }
        let Some(offset) = text.find(&question) else {
            continue;
        };
        let Some(panel) = next_element(*h) else {
            continue;
        };
        let Some(field) = panel
            .descendants()
            .filter_map(ElementRef::wrap)
            .take(48)
            .find(|n| named(*n, "field--name-field-paragraph-text"))
        else {
            continue;
        };
        if !field.child_elements().all(|n| n.value().name() == "p") {
            continue;
        }
        let Some(lines) = field
            .child_elements()
            .map(|n| prose(n, segments))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if lines.len() >= 2 && lines.iter().all(|line| !text.contains(line)) {
            text.insert_str(
                offset + question.len(),
                &format!("\n\n{}", lines.join("\n\n")),
            );
        }
    }
}

fn opener_text(e: ElementRef, segments: &HashSet<&str>, min: usize) -> Option<String> {
    if e.ancestors()
        .chain(e.descendants())
        .filter_map(ElementRef::wrap)
        .any(|n| super::sponsored_element(n) || named(n, "promo") || named(n, "related"))
    {
        return None;
    }
    checked_prose(e, segments, min)
}

// Only restore context for an already selected, unambiguous paragraph.
fn context_line(e: ElementRef, segments: &HashSet<&str>, min: usize) -> Option<String> {
    let line = context_prose(e, segments, min, true)?;
    let linked: usize = e
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|a| a.value().name() == "a")
        .map(|a| visible_heading(a, segments).len())
        .sum();
    (linked * 2 < line.len()).then_some(line)
}

fn section_context(body: ElementRef, text: &mut String, segments: &HashSet<&str>) {
    let entry = named(body, "entry-content");
    let article = named(body, "article-body");
    if entry {
        let mut children = body.child_elements();
        if let (Some(first), Some(space), Some(last), None) = (
            children.next(),
            children.next(),
            children.next(),
            children.next(),
        ) {
            if [first, space, last].iter().all(|e| {
                e.value().name() == "div"
                    && e.value().attrs().next().is_none()
                    && e.child_elements().next().is_none()
            }) && visible_heading(space, segments).is_empty()
                && context_line(first, segments, 60).as_deref() == Some(text.as_str())
            {
                if let Some(end) =
                    context_line(last, segments, 150).filter(|end| !text.contains(end))
                {
                    text.push_str("\n\n");
                    text.push_str(&end);
                }
            }
        }
    }
    if article {
        split_opening(body, text, segments);
    }
    let repeated = entry
        && body
            .child_elements()
            .filter(|e| e.value().name() == "h1")
            .nth(1)
            .is_some();
    for label in body
        .child_elements()
        .filter(|e| matches!(e.value().name(), "p" | "h1" | "h3") || named(*e, "tier-price"))
    {
        let Some(next) = next_element(label) else {
            continue;
        };
        let mut anchor = next;
        let tier =
            named(label, "tier-price") && named(next, "tier-body") && named(body, "tier-row");
        if label.value().name() == "p"
            && label.value().classes().any(|c| {
                c.strip_suffix("__cardTitle").is_some_and(|prefix| {
                    next.value()
                        .classes()
                        .any(|v| v.strip_suffix("__article") == Some(prefix))
                })
            })
        {
            let Some(first) = next
                .child_elements()
                .next()
                .filter(|n| n.value().name() == "p")
            else {
                continue;
            };
            anchor = first;
        } else if !(tier
            || next.value().name() == "p"
                && ((repeated && label.value().name() == "h1")
                    || (label.value().name() == "h3"
                        && label.child_elements().any(|a| named(a, "inner-link-tag")))))
        {
            continue;
        }
        let Some(mut heading) = context_line(label, segments, 3) else {
            continue;
        };
        if tier {
            heading = label
                .text()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
        }
        let Some(line) = context_line(anchor, segments, if tier { 20 } else { 50 }) else {
            continue;
        };
        if heading.len() > 360
            || text.contains(&heading)
            || text.split("\n\n").filter(|s| *s == line).count() != 1
        {
            continue;
        }
        if let Some(pos) = text
            .find(&line)
            .filter(|pos| *pos == 0 || text[..*pos].ends_with("\n\n"))
        {
            if label.value().name() == "h1" && pos == 0 {
                continue;
            }
            text.insert_str(pos, &format!("{heading}\n\n"));
        }
    }
}

// A newsletter aside can split the opening into two unclassed wrappers.
// Ignore the aside and embedded charts. Require the next section in full.
fn split_opening(body: ElementRef, text: &mut String, segments: &HashSet<&str>) {
    let mut nodes = body.child_elements();
    let (Some(left), Some(aside), Some(right)) = (nodes.next(), nodes.next(), nodes.next()) else {
        return;
    };
    if aside.value().name() != "aside"
        || [left, right]
            .iter()
            .any(|e| e.value().name() != "div" || e.value().attrs().next().is_some())
    {
        return;
    }
    // Some layouts restart the article body after a hidden ad and related links.
    let section_title = match nodes.next() {
        Some(title) => Some(title),
        None => body
            .next_siblings()
            .filter_map(ElementRef::wrap)
            .take(3)
            .find(|n| n.value().name() != "aside" && !named(*n, "hidden"))
            .filter(|n| named(*n, "article-body"))
            .and_then(|n| n.child_elements().next()),
    };
    let Some(title) = section_title.filter(|n| n.value().name() == "h2") else {
        return;
    };
    let Some(p) = next_element(title).filter(|n| n.value().name() == "p") else {
        return;
    };
    let (Some(heading), Some(anchor)) = (
        context_line(title, segments, 5),
        context_line(p, segments, 60),
    ) else {
        return;
    };
    if !text.starts_with(&format!("{heading}\n\n{anchor}")) {
        return;
    }
    let mut lines = Vec::new();
    for wrapper in [left, right] {
        for e in wrapper.child_elements() {
            if e.attr("role") == Some("figure") {
                continue;
            }
            let min = match e.value().name() {
                "p" => 60,
                "h2" => 5,
                _ => return,
            };
            let Some(line) = context_line(e, segments, min).filter(|s| !text.contains(s)) else {
                return;
            };
            lines.push(line);
        }
    }
    if lines.len() >= 2 {
        text.insert_str(0, &format!("{}\n\n", lines.join("\n\n")));
    }
}

// A briefing may use an entire sentence as a source link. Require
// punctuation outside the link and the selected paragraph and next heading.
fn briefing_links(body: ElementRef, text: &mut String, segments: &HashSet<&str>) {
    for p in body.child_elements().filter(|e| e.value().name() == "p") {
        let Some(a) = p.child_elements().next() else {
            continue;
        };
        if a.value().name() != "a"
            || a.attr("data-component") != Some("Link")
            || !a
                .attr("href")
                .is_some_and(|s| s.starts_with('/') && !s.starts_with("//"))
            || p.child_elements().nth(1).is_some()
            || a.child_elements().next().is_some()
        {
            continue;
        }
        let Some(line) = context_prose(p, segments, 45, true) else {
            continue;
        };
        if line.strip_suffix('.') != Some(visible_heading(a, segments).as_str())
            || text.contains(&line)
        {
            continue;
        }
        let (Some(prev), Some(next)) = (
            p.prev_siblings().find_map(ElementRef::wrap),
            next_element(p),
        ) else {
            continue;
        };
        if prev.value().name() != "p" || next.value().name() != "h2" {
            continue;
        }
        if let (Some(before), Some(after)) = (
            context_line(prev, segments, 60),
            context_line(next, segments, 5),
        ) {
            if let Some(at) = text.find(&format!("{before}\n\n{after}")) {
                text.insert_str(at + before.len(), &format!("\n\n{line}"));
            }
        }
    }
}

fn editorial_intro(
    doc: &scraper::Html,
    e: ElementRef,
    text: &str,
    segments: &HashSet<&str>,
) -> Option<String> {
    let matches_meta = |key: &str, line: &str| {
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
            .any(|m| {
                m.value().name() == "meta"
                    && m.attr("property").or_else(|| m.attr("name")) == Some(key)
                    && m.attr("content").is_some_and(|s| normalize(s) == line)
            })
    };
    // Detached abstracts and list introductions must point to the first
    // selected passage in the same container.
    let selected = |n: ElementRef| {
        context_line(n, segments, 60)
            .is_some_and(|line| text.split("\n\n").next() == Some(line.as_str()))
    };
    if named(e, "c-article-abstract") {
        let wrapper = e.parent().and_then(ElementRef::wrap)?;
        let section = wrapper
            .next_siblings()
            .filter_map(ElementRef::wrap)
            .take(4)
            .find(|n| named(*n, "c-article-section"))?;
        let first = section
            .child_elements()
            .next()
            .filter(|n| n.value().name() == "p")?;
        if !selected(first) {
            return None;
        }
        let p = e
            .child_elements()
            .next()
            .filter(|n| n.value().name() == "p")?;
        return context_line(p, segments, 80);
    }
    if named(e, "field--name-body") && named(e, "field--type-text-with-summary") {
        let mut children = e.child_elements();
        let (summary, body) = (children.next()?, children.next()?);
        let first = body
            .descendants()
            .filter_map(ElementRef::wrap)
            .find(|n| n.value().name() == "li")?;
        if !selected(first) {
            return None;
        }
        let lead = summary
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|n| n.value().name() == "p")
            .last()?;
        let line = context_line(lead, segments, 100)?;
        if matches_meta("description", &visible_heading(summary, segments)) {
            return Some(line);
        }
        return None;
    }
    if e.value()
        .classes()
        .any(|c| c.contains("__ArticleApertureContainer"))
    {
        let article = e
            .parent()
            .and_then(ElementRef::wrap)
            .filter(|n| n.value().name() == "article" && named(*n, "article-body"))?;
        let report = article
            .child_elements()
            .find(|n| n.value().name() == "article")?;
        let first = report
            .descendants()
            .filter_map(ElementRef::wrap)
            .find(|n| n.value().name() == "p" && named(*n, "body-paragraph"))?;
        if !selected(first) {
            return None;
        }
        let mut nodes = e.descendants().filter_map(ElementRef::wrap);
        let caption = nodes.find(|n| {
            n.value().name() == "figcaption"
                && n.value()
                    .classes()
                    .any(|c| c.contains("__LeadArtFigcaption"))
        })?;
        let deck = nodes.find(|n| {
            n.value().name() == "p"
                && n.value()
                    .classes()
                    .any(|c| c.contains("__ArticleApertureSubHeadline"))
        })?;
        let detail = context_line(caption, segments, 70)?;
        let lead = context_line(deck, segments, 80)?;
        if matches_meta("description", &lead) && !text.contains(&detail) && !text.contains(&lead) {
            return Some(format!("{detail}\n\n{lead}"));
        }
        return None;
    }
    if named(e, "artContent") {
        let mut nodes = e.child_elements();
        let panel = nodes.next().filter(|n| named(*n, "storyParagraphFigure"))?;
        let section = nodes.next().filter(|n| named(*n, "content"))?;
        let first = nodes.next().filter(|n| n.value().name() == "p")?;
        let mut parts = section.child_elements();
        let heading = parts.next().filter(|n| n.value().name() == "h2")?;
        let quote = parts.next().filter(|n| n.value().name() == "p")?;
        if parts.next().is_some()
            || !selected(first)
            || context_line(heading, segments, 5).is_none()
        {
            return None;
        }
        let p = panel
            .child_elements()
            .next()
            .filter(|n| n.value().name() == "p")?;
        let lead = context_line(p, segments, 100)?;
        let line = context_line(quote, segments, 60)?;
        if !text.contains(&line) && !text.contains(&lead) {
            return Some(format!("{lead}\n\n{line}"));
        }
        return None;
    }
    if named(e, "b-lead-art") {
        let report = e
            .next_siblings()
            .filter_map(ElementRef::wrap)
            .take(3)
            .find(|n| n.value().name() == "article")?;
        let anchor = report.child_elements().find(|n| n.value().name() == "p")?;
        if !text.starts_with(&context_line(anchor, segments, 60)?) {
            return None;
        }
        let caption = e
            .child_elements()
            .find(|n| n.value().name() == "figure")?
            .child_elements()
            .find(|n| n.value().name() == "figcaption")?;
        let line = context_line(caption, segments, 80)?;
        return matches_meta("og:image:alt", &line).then_some(line);
    }
    if let Some(p) = e
        .child_elements()
        .find(|n| n.attr("data-manual") == Some("teaserText") && n.value().name() == "p")
    {
        let story = p
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|n| n.value().name() == "article")?;
        let anchor = story
            .descendants()
            .filter_map(ElementRef::wrap)
            .find(|n| n.attr("data-manual") == Some("paragraph") && n.value().name() == "p")?;
        let selected = context_line(anchor, segments, 80)?;
        if text.split("\n\n").take(2).any(|s| s == selected) {
            return context_line(p, segments, 80);
        }
    }
    let h = e
        .child_elements()
        .next()
        .filter(|n| n.value().name() == "h1")?;
    let deck = next_element(h).filter(|n| {
        n.value().name() == "h2" && n.attr("id").is_some_and(|s| s.ends_with("_bajadaNoticia"))
    })?;
    let line = context_line(deck, segments, 60)?;
    if !matches_meta("description", &line) {
        return None;
    }
    let wrapper = e.ancestors().nth(1).and_then(ElementRef::wrap)?;
    let report = wrapper
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|n| n.attr("id").is_some_and(|s| s.ends_with("_textoNoticia")))?;
    report
        .descendants()
        .filter_map(ElementRef::wrap)
        .any(|n| {
            n.value().name() == "li"
                && context_line(n, segments, 20).is_some_and(|s| text.starts_with(&s))
        })
        .then_some(line)
}

pub(super) fn openers(doc: &scraper::Html, text: &mut String, segments: &HashSet<&str>) {
    let completed = std::cell::OnceCell::new();
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| e.value().name() == "div")
    {
        if e.value()
            .classes()
            .any(|c| c.starts_with("ArticleRender_article__"))
        {
            briefing_links(e, text, segments);
        }
        if let Some(lead) = editorial_intro(doc, e, text, segments).filter(|s| !text.contains(s)) {
            text.insert_str(0, &format!("{lead}\n\n"));
        }
        section_context(e, text, segments);
        if named(e, "standard-custom") || named(e, "tdb-block-inner") {
            for wrapper in e
                .child_elements()
                .filter(|n| n.value().name() == "div" && n.value().attrs().next().is_none())
            {
                if let Some(p) = wrapped_paragraph(wrapper) {
                    fill_gap(wrapper, p, None, text, segments);
                }
            }
        } else if named(e, "b-good-to-know__content")
            || named(e, "lf-gut-blog-post-cta-efference__lede")
        {
            let owner = e
                .ancestors()
                .filter_map(ElementRef::wrap)
                .take(2)
                .find(|n| {
                    named(*n, "b-good-to-know") || named(*n, "lf-gut-blog-post-cta-efference")
                });
            if let (Some(owner), Some(p)) = (
                owner,
                e.child_elements()
                    .next()
                    .filter(|n| n.value().name() == "p" && named(*n, "wp-block-paragraph")),
            ) {
                fill_gap(owner, p, None, text, segments);
            }
        } else if named(e, "artContent") {
            for block in e
                .child_elements()
                .filter(|n| n.value().name() == "div" && named(*n, "content"))
            {
                let mut children = block.child_elements();
                if let (Some(h), Some(p), None) =
                    (children.next(), children.next(), children.next())
                {
                    if h.value().name() == "h3" && p.value().name() == "p" {
                        fill_gap(block, p, Some(h), text, segments);
                    }
                }
            }
        }
        if named(e, "article-body") && text.contains("\n\n*") {
            restore_bullets(e, text, segments);
        }
        let lead = if named(e, "single-excerpt") {
            Some((e, next_element(e).filter(|n| named(*n, "single-content"))))
        } else if super::has_itemprop(e, "articleBody")
            && next_element(e).is_some_and(|n| named(n, "ql-editor"))
        {
            e.child_elements()
                .find(|n| n.value().name() == "p")
                .map(|p| (p, next_element(e)))
        } else if named(e, "article-body") || named(e, "in-artigo__corpo") {
            let mut siblings = e.prev_siblings().filter_map(ElementRef::wrap);
            siblings
                .find(|p| {
                    p.value().name() == "p"
                        && (named(*p, "linha-fina") || named(*p, "leading-relaxed"))
                })
                .filter(|_| siblings.next().is_some_and(|h| h.value().name() == "h1"))
                .map(|p| (p, Some(e)))
        } else {
            None
        };
        let Some((lead, Some(body))) = lead else {
            continue;
        };
        let Some(anchor) = body
            .child_elements()
            .next()
            .filter(|n| n.value().name() == "p")
        else {
            continue;
        };
        let segments = if lead.ancestors().filter_map(ElementRef::wrap).any(|n| {
            n.attr("hidden").is_some() && n.attr("id").is_some_and(|id| id.starts_with("S:"))
        }) {
            completed.get_or_init(|| {
                super::stream::completed_segments(doc, &mut std::collections::HashMap::new())
            })
        } else {
            segments
        };
        let anchor = visible_heading(anchor, segments);
        if anchor.chars().nth(49).is_none()
            || !text.split("\n\n").take(2).any(|line| line == anchor)
        {
            continue;
        }
        if let Some(s) = opener_text(lead, segments, 60).filter(|s| !text.contains(s)) {
            if let Some(pos) = text.find(&anchor) {
                text.insert_str(pos, &format!("{s}\n\n"));
                return;
            }
        }
    }
}

// Some editors encode lists as consecutive plain divs. Recover short items
// only when longer items were selected between the same two paragraphs.
fn restore_bullets(body: ElementRef, text: &mut String, segments: &HashSet<&str>) {
    let mut prev: Option<String> = None;
    let mut rows = Vec::new();
    for n in body.child_elements() {
        if n.value().name() == "div"
            && n.child_elements()
                .next()
                .is_some_and(|child| child.value().name() == "br")
            && n.text().all(|s| s.trim().is_empty())
        {
            continue;
        }
        let value = if n.value().name() == "div" && n.child_elements().next().is_none() {
            opener_text(n, segments, 3)
        } else {
            None
        };
        if let Some(s) = value.as_ref().filter(|s| s.starts_with('*')) {
            rows.push(s.clone());
            continue;
        }
        if let (Some(start), Some(end)) = (&prev, &value) {
            if rows.len() >= 3 && text.contains(start.as_str()) && start.ends_with(':') {
                let prefix = format!("{start}\n\n");
                if let Some((_, tail)) = text.split_once(&prefix) {
                    if let Some((selected, _)) = tail.split_once(&format!("\n\n{end}")) {
                        if selected.starts_with('*')
                            && selected
                                .split("\n\n")
                                .all(|s| rows.iter().any(|row| row == s))
                        {
                            *text = text.replacen(
                                &format!("{prefix}{selected}"),
                                &format!("{prefix}{}", rows.join("\n\n")),
                                1,
                            );
                            return;
                        }
                    }
                }
            }
        }
        rows.clear();
        prev = value;
    }
}

// Pasted report paragraphs sometimes retain a stack of empty editor wrappers.
// Stop at any competing content, attributes or named story boundary.
fn wrapped_paragraph(mut node: ElementRef) -> Option<ElementRef> {
    for _ in 0..20 {
        let mut children = node.child_elements();
        let child = children.next()?;
        if child.value().name() == "p" {
            return children
                .all(|n| n.value().name() == "figure")
                .then_some(child);
        }
        if children.next().is_some()
            || !matches!(child.value().name(), "article" | "div")
            || child.value().attrs().next().is_some()
        {
            return None;
        }
        node = child;
    }
    None
}

fn fill_gap(
    block: ElementRef,
    p: ElementRef,
    heading: Option<ElementRef>,
    text: &mut String,
    segments: &HashSet<&str>,
) {
    let Some(next) = next_element(block) else {
        return;
    };
    let after = visible_heading(next, segments);
    if after.chars().nth(19).is_none() {
        return;
    }
    let Some(prev) = block.prev_siblings().find_map(ElementRef::wrap) else {
        return;
    };
    let Some(mut line) = opener_text(p, segments, 60).or_else(|| {
        // The explanatory panel may cite a source in an inline link.
        if !named(block, "lf-gut-blog-post-cta-efference")
            || p.ancestors()
                .chain(p.descendants())
                .filter_map(ElementRef::wrap)
                .any(|n| {
                    hidden_control(n)
                        || access_marker(n)
                        || hidden(n, true, segments, false, false)
                        || super::sponsored_element(n)
                        || named(n, "promo")
                        || named(n, "related")
                        || matches!(n.value().name(), "aside" | "footer" | "form")
                })
            || p.child_elements()
                .any(|n| n.value().name() != "a" || n.child_elements().next().is_some())
        {
            return None;
        }
        let s = visible_heading(p, segments);
        (s.chars().nth(99).is_some() && s.len() < 3000).then_some(s)
    }) else {
        return;
    };
    if text.contains(&line) {
        return;
    }
    let mut before = visible_heading(prev, segments);
    if let Some(h) = heading {
        let Some(title) = opener_text(h, segments, 5) else {
            return;
        };
        line = format!("{title}\n\n{line}");
        if named(prev, "storyParagraphFigure") && text.starts_with(&after) {
            if let Some(lead) = prev
                .child_elements()
                .next()
                .filter(|n| n.value().name() == "p")
                .and_then(|n| opener_text(n, segments, 60))
            {
                text.insert_str(0, &format!("{lead}\n\n{line}\n\n"));
            }
            return;
        }
    } else {
        for h in block
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|n| {
                matches!(n.value().name(), "h2" | "h3")
                    || named(*n, "lf-gut-blog-post-cta-efference__title")
            })
        {
            before.push_str("\n\n");
            before.push_str(&visible_heading(h, segments));
        }
    }
    if prev.value().name() == "p" && before.chars().nth(39).is_some() {
        if let Some(pos) = text.find(&format!("{before}\n\n{after}")) {
            text.insert_str(pos + before.len(), &format!("\n\n{line}"));
        }
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;
    #[test]
    fn glossary_panels_ignore_navigation_and_dialogs() {
        let lead = "Researchers studied the effects of increased funding on transit services over three years.";
        for tag in ["div", "nav", "dialog"] {
            let doc = scraper::Html::parse_document(&format!(
                "<meta property='og:description' content='{lead}'><main><{tag}><div data-glossary-root class='prose'><p>{lead}</p><p>Additional details.</p></div></{tag}></main>"
            ));
            assert_eq!(panels(&doc, lead).is_some(), tag == "div", "{tag}");
        }
    }
}
