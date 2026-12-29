//! Recover only publisher-corroborated stories from otherwise inert markup.
use crate::{embedded, normalize};
use scraper::{ElementRef, Html};

// A component's default slot may contain the whole page. Require one
// primary section, an independently named story and a matching lead.
// Do not render components or treat arbitrary template text as visible.
pub(crate) fn default_story(doc: &Html, url: &str) -> Option<String> {
    let root = doc.root_element();
    let meta = |name| super::public_copy::unique_meta(root, url, name);
    let declared = meta("og:url")?;
    if meta("og:type")? != "article"
        || declared.is_empty()
        || !(url == declared
            || url
                .split_once('?')
                .is_some_and(|(base, _)| base == declared))
        || embedded::disputed_publication(root, url)
    {
        return None;
    }
    let gated = |e: ElementRef| {
        crate::excluded_photo(e)
            || e.value()
                .attrs()
                .any(|(k, _)| matches!(k, "v-if" | "v-else" | "v-else-if" | "v-show" | "v-for"))
    };
    let unavailable = |e: ElementRef| gated(e) || super::public_copy::conflicting_region(e, url);
    let mut mains = root
        .descendent_elements()
        .filter(|n| n.value().name() == "main" || n.attr("role") == Some("main"));
    let main = mains.next()?;
    let mut templates = main
        .ancestors()
        .filter_map(ElementRef::wrap)
        .filter(|n| n.value().name() == "template");
    let slot = templates.next()?;
    if mains.next().is_some()
        || templates.next().is_some()
        || slot.attr("v-slot:default").is_none()
        || slot
            .parent()
            .and_then(ElementRef::wrap)
            .is_none_or(|e| !e.value().name().contains('-'))
    {
        return None;
    }
    let mut headings = main
        .descendent_elements()
        .filter(|e| matches!(e.value().name(), "h1" | "h2"));
    let heading = headings.next()?;
    let section = heading
        .ancestors()
        .filter_map(ElementRef::wrap)
        .take_while(|e| *e != main)
        .find(|e| matches!(e.value().name(), "section" | "article"))?;
    let title = crate::title_key(&normalize(&heading.text().collect::<String>()));
    let social = meta("og:title")?;
    let short = social
        .rsplit_once(['(', '（'])
        .filter(|(_, s)| s.ends_with([')', '）']))
        .map(|(s, _)| s.trim());
    if headings.next().is_some()
        || title.is_empty()
        || !(crate::title_key(social) == title
            || short.is_some_and(|s| crate::title_key(s) == title))
        || heading
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|e| unavailable(e) || (e.value().name() == "template" && e != slot))
        || heading.descendent_elements().any(unavailable)
    {
        return None;
    }
    let mut columns = section.descendent_elements().filter(|e| {
        e.child_elements()
            .filter(|n| n.value().name() == "p")
            .nth(1)
            .is_some()
    });
    let body = columns.next()?;
    if columns.next().is_some()
        || std::iter::once(body)
            .chain(
                body.ancestors()
                    .filter_map(ElementRef::wrap)
                    .take_while(|e| *e != section),
            )
            .any(|e| {
                unavailable(e) || matches!(e.value().name(), "article" | "template" | "section")
            })
    {
        return None;
    }
    let mut lines = Vec::new();
    let mut paragraphs = 0;
    let lead: String = normalize(meta("og:description")?)
        .chars()
        .take(48)
        .collect();
    for n in body
        .child_elements()
        .filter(|n| matches!(n.value().name(), "p" | "h3" | "h4"))
    {
        if n.descendants().filter_map(ElementRef::wrap).any(|e| {
            // Inline links can name a person or institution within prose.
            if e.value().name() == "a" {
                return gated(e)
                    || crate::restricted_region(e)
                    || super::public_copy::conflicting_labels(e, url)
                    || !e.attr("href").is_some_and(|s| {
                        s.starts_with('/') || s.starts_with("https://") || s.starts_with("http://")
                    });
            }
            unavailable(e) || matches!(e.value().name(), "script" | "style" | "template" | "iframe")
        }) {
            continue;
        }
        let line = normalize(&crate::text_with_breaks(n));
        if line.is_empty()
            || n.child_elements()
                .any(|e| e.value().name() == "a" && normalize(&crate::text_with_breaks(e)) == line)
        {
            continue;
        }
        if n.value().name() == "p" {
            if paragraphs == 0 && (lead.chars().count() < 32 || !line.starts_with(&lead)) {
                return None;
            }
            paragraphs += 1;
        }
        lines.push(line);
    }
    (paragraphs >= 2).then(|| lines.join("\n\n"))
}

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

// A press release may put its entire public copy in the NewsArticle
// description. Use the template only to restore its original boundaries.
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

// A lazy section in a public story may point outside the article. The
// template only restores the boundaries of an independently published
// body. Require every word in that body, in order, before changing a deck.
pub(crate) fn lazy_report(doc: &Html, url: &str, article: &crate::Article) -> Option<String> {
    let root = doc.root_element();
    let meta = |name| super::public_copy::unique_meta(root, url, name);
    if url.is_empty()
        || meta("og:url")? != url
        || normalize(meta("og:title")?) != article.title
        || normalize(meta("og:description")?) != article.text
        || !crate::layout_recovery::Page::new(doc, url).permits_recovery()
    {
        return None;
    }
    let super::ArticleRecord::Single(copy) =
        super::matching_article(doc, &article.title, url, "Article", |item, _, addressed| {
            if !addressed || super::unpublished_or_restricted(item) {
                return None;
            }
            Some(normalize(item["articleBody"].as_str()?))
        })
    else {
        return None;
    };
    let mut headings = root.descendent_elements().filter(|e| {
        e.value().name() == "h1" && normalize(&e.text().collect::<String>()) == article.title
    });
    let h = headings.next()?;
    // A site header can supply an alternate search title. It cannot
    // introduce a second, contradictory headline inside the story.
    let label = |e: ElementRef| normalize(&e.text().collect::<String>());
    let title = label(
        root.descendent_elements()
            .find(|n| n.value().name() == "title")?,
    );
    let mut header_alias = false;
    for other in root
        .descendent_elements()
        .filter(|n| n.value().name() == "h1" && *n != h)
    {
        if label(other) != title
            || !other
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|n| n.value().name() == "header")
            || other
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|n| matches!(n.value().name(), "main" | "article"))
        {
            return None;
        }
        header_alias = true;
    }
    if !header_alias && !title.contains(&article.title) {
        return None;
    }
    let story = h
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "article")?;
    let blocked = |n: ElementRef| {
        crate::owner_layout::disputed_report(n, url)
            || super::public_copy::conflicting_attributes(n, url)
    };
    // Find the opening paragraph first. This keeps lookup linear even on
    // pages with thousands of placeholders for other components.
    let mut openings = root.descendent_elements().filter(|n| {
        n.value().name() == "p" && {
            let text = normalize(&n.text().collect::<String>());
            !text.is_empty() && copy.starts_with(&text)
        }
    });
    let opening = openings.next()?;
    let column = opening.parent()?;
    let slot = opening
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|n| n.value().name() == "template")?;
    let id = slot.attr("id").filter(|id| !id.is_empty())?;
    let mut refs = root
        .descendent_elements()
        .filter(|e| e.attr("data-template") == Some(id));
    let anchor = refs.next()?;
    let same_owner = |n: ElementRef| {
        n.ancestors()
            .filter_map(ElementRef::wrap)
            .find(|e| e.value().name() == "article")
            == Some(story)
    };
    if openings.next().is_some()
        || headings.next().is_some()
        || refs.next().is_some()
        || !same_owner(anchor)
        || root
            .descendent_elements()
            .any(|n| n != slot && n.attr("id") == Some(id))
        || h.ancestors()
            .chain(anchor.ancestors())
            .chain(slot.ancestors())
            .filter_map(ElementRef::wrap)
            .any(|n| {
                blocked(n)
                    || n.value().name() == "template"
                    || (n.value().name() == "article" && n != story)
            })
        || [anchor, h].into_iter().any(blocked)
        || crate::owner_layout::disputed_slot(slot, url)
    {
        return None;
    }
    let mut rest = copy.as_str();
    let mut lines = Vec::new();
    // Direct prose and lists must agree completely. Skip the contents of
    // unrelated widgets, never skip a conflicting paragraph in the column.
    let column = ElementRef::wrap(column)?;
    if column
        .ancestors()
        .filter_map(ElementRef::wrap)
        .take_while(|e| *e != slot)
        .chain(std::iter::once(column))
        .any(|e| blocked(e) || e.value().name() == "article")
    {
        return None;
    }
    // A later revision might be outside the matched column. Ignore
    // short utility labels, but not substantive unaccounted prose or figures.
    let mut extra = String::new();
    for n in slot.descendants() {
        let Some(text) = n.value().as_text().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        if n.ancestors()
            .take_while(|p| p.id() != slot.id())
            .filter_map(ElementRef::wrap)
            .any(|e| {
                matches!(e.value().name(), "script" | "style" | "a" | "noscript")
                    || (e.parent() == Some(*column)
                        && matches!(e.value().name(), "p" | "h2" | "h3" | "h4" | "ul" | "ol"))
            })
        {
            continue;
        }
        extra.push_str(text.trim());
    }
    if extra.contains(char::is_numeric)
        || extra.contains(crate::SENTENCE_ENDS)
        || extra.chars().nth(79).is_some()
    {
        return None;
    }
    for block in column.child_elements() {
        let list = matches!(block.value().name(), "ul" | "ol");
        if !list && !matches!(block.value().name(), "p" | "h2" | "h3" | "h4") {
            continue;
        }
        if blocked(block) {
            return None;
        }
        for p in std::iter::once(block)
            .filter(|_| !list)
            .chain(block.child_elements().filter(|_| list))
        {
            if list && p.value().name() != "li"
                || p.descendants().filter_map(ElementRef::wrap).any(|n| {
                    crate::owner_layout::disputed_report(n, url)
                        || matches!(
                            n.value().name(),
                            "style"
                                | "script"
                                | "noscript"
                                | "template"
                                | "del"
                                | "s"
                                | "div"
                                | "table"
                        )
                })
            {
                return None;
            }
            // Adjacent numeric spans can represent the old and the new
            // figure. A flattened record alone cannot disambiguate those.
            let mut previous_digit = false;
            for chunk in p.text() {
                if previous_digit && chunk.starts_with(char::is_numeric) {
                    return None;
                }
                previous_digit = chunk.ends_with(char::is_numeric);
            }
            let line = normalize(&crate::text_with_breaks(p));
            if !line.is_empty() {
                rest = rest.strip_prefix(&line)?.trim_start();
                lines.push(line);
            }
        }
    }
    if !rest.is_empty() || lines.len() < 2 {
        return None;
    }
    if lines.first()? != &article.text {
        lines.insert(0, article.text.clone());
    }
    Some(lines.join("\n\n"))
}
