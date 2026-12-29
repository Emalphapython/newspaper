//! Retain data omitted between selected captions or beside selected prose.
use super::{access_marker, hidden_control, id_or_class, named, normalize, NOISE, RESTRICTED};
use scraper::{ElementRef, Html, Selector};
use std::sync::LazyLock;

fn blocked(n: ElementRef) -> bool {
    hidden_control(n)
        || access_marker(n)
        || id_or_class(n).any(|v| RESTRICTED.is_match(v) || NOISE.is_match(v))
        || matches!(
            n.value().name(),
            "nav"
                | "footer"
                | "template"
                | "script"
                | "style"
                | "form"
                | "dialog"
                | "button"
                | "noscript"
        )
        || supplemental(n)
}

fn supplemental(n: ElementRef) -> bool {
    // Layout classes such as no-sidebar and sidebar__main describe the
    // page, not the role of this element. Match complete tokens only.
    super::visibility_attrs(n).declared_promotion
        || n.attr("role")
            .is_some_and(|s| s.eq_ignore_ascii_case("complementary"))
        || id_or_class(n)
            .flat_map(str::split_ascii_whitespace)
            .any(|s| {
                [
                    "sponsored",
                    "sponsored-content",
                    "sidebar",
                    "article-sidebar",
                ]
                .iter()
                .any(|label| s.eq_ignore_ascii_case(label))
            })
}

// Ordinary paragraph scoring can also collect the entire figure as text.
// Stop at the nearest article so a sidebar elsewhere on the page cannot
// suppress a standalone story with its own figures.
pub(super) fn supplemental_figure(n: ElementRef) -> bool {
    n.descendent_elements()
        .any(|child| child.value().name() == "table")
        && (std::iter::once(n)
            .chain(n.ancestors().filter_map(ElementRef::wrap))
            .take_while(|a| a.value().name() != "article")
            .any(supplemental)
            // Scoring flattens caption and cells into one passage. A
            // sponsored row must not enter through that second path.
            || n.descendent_elements().any(supplemental))
}

// Percentage headings can enter through ordinary scoring as well as restore.
pub(super) fn excluded_callout(n: ElementRef) -> bool {
    let Some(parent) = n.parent().and_then(ElementRef::wrap) else {
        return false;
    };
    parent
        .attr("class")
        .is_some_and(|c| c.contains("td-paragraph-padding-"))
        && (n
            .descendent_elements()
            .any(|e| e.value().name() == "a" || supplemental(e))
            || std::iter::once(n)
                .chain(n.ancestors().filter_map(ElementRef::wrap))
                .take_while(|a| a.value().name() != "article")
                .any(|e| supplemental(e) || e.value().name() == "a"))
}

fn visible(n: ElementRef) -> bool {
    !n.descendent_elements()
        .any(|e| e.value().name() == "aside" || blocked(e))
}

fn words(n: ElementRef) -> String {
    normalize(&n.text().collect::<Vec<_>>().join(" "))
}

fn insert(body: &mut String, anchor: &str, data: &str) {
    if anchor.chars().count() < 12
        || data.is_empty()
        || body.contains(data)
        || body.matches(anchor).count() != 1
    {
        return;
    }
    if let Some((before, after)) = body.split_once(anchor) {
        if !after.is_empty() && !after.starts_with("\n\n") {
            return;
        }
        let at = before.len() + anchor.len();
        body.insert_str(at, &format!("\n\n{data}"));
    }
}

fn preceding(n: ElementRef) -> Option<String> {
    n.prev_siblings()
        .filter_map(ElementRef::wrap)
        .find(|e| words(*e) != ".")
        .filter(|e| matches!(e.value().name(), "p" | "h2" | "h3") && visible(*e))
        .map(|e| normalize(&e.text().collect::<String>()))
}

fn chart(n: ElementRef, body: &mut String) {
    let Some(anchor) = preceding(n) else { return };
    let mut parts = n
        .child_elements()
        .filter(|e| e.value().name() != "style")
        .collect::<Vec<_>>()
        .into_iter();
    let Some(first) = parts.next() else { return };
    if first.value().name() == "svg"
        && first.attr("role") == Some("img")
        && first.attr("aria-label").is_some()
        && visible(n)
    {
        snapshot(n, first, &anchor, body);
        // A month followed by a year is also a label and a number.
        // Require a decimal quote so calendar ticks cannot qualify.
        static PRICE: LazyLock<regex::Regex> =
            LazyLock::new(|| regex::Regex::new(r"^[^:]*\p{L}[^:]* [0-9]+[.,][0-9]+$").unwrap());
        let facts: Vec<_> = first
            .descendent_elements()
            .filter(|e| e.value().name() == "text")
            .map(words)
            .filter(|s| PRICE.is_match(s))
            .collect();
        if (2..=32).contains(&facts.len()) {
            if anchor.chars().count() < 12 {
                // Short headings require corroboration from the following prose.
                if let Some(next) =
                    super::next_element(n).filter(|p| p.value().name() == "p" && visible(*p))
                {
                    let context = format!(
                        "{anchor}\n\n{}",
                        normalize(&next.text().collect::<String>())
                            .chars()
                            .take(25)
                            .collect::<String>()
                    );
                    if context.chars().count() > 20 && body.matches(&context).count() == 1 {
                        let Some(start) = body.find(&context) else {
                            return;
                        };
                        let pos = start + anchor.len();
                        body.insert_str(pos, &format!("\n\n{}", facts.join("\n")));
                    }
                }
                return;
            }
            insert(body, &anchor, &facts.join("\n"));
        }
        return;
    }
    if first.value().name() != "h3"
        || n.attr("aria-label").is_none()
        || !visible(first)
        || !parts.clone().all(visible)
    {
        return;
    }
    let Some(unit) = parts.next().filter(|e| named(*e, "unit")) else {
        return;
    };
    let Some(source) = parts
        .clone()
        .next_back()
        .filter(|e| e.value().name() == "figcaption")
    else {
        return;
    };
    if parts.clone().any(|e| named(e, "plot")) && parts.clone().any(|e| named(e, "legend")) {
        // A market-share chart can match the social-share noise rule.
        if hidden_control(n)
            || access_marker(n)
            || supplemental(n)
            || id_or_class(n)
                .any(|v| RESTRICTED.is_match(v) || NOISE.is_match(v.trim_end_matches("-share")))
        {
            return;
        }
        let rows = std::iter::once(first)
            .chain([unit])
            .chain(parts)
            .map(words)
            .filter(|r| !body.contains(r))
            .collect::<Vec<_>>();
        let at = if body.contains(&words(unit)) {
            format!("{}\n\n{}", words(first), words(unit))
        } else {
            anchor
        };
        insert(body, &at, &rows.join("\n"));
    } else if !blocked(n) && body.contains(&words(source)) {
        let rows: Vec<_> = parts.filter(|e| named(*e, "item")).map(words).collect();
        if rows.len() >= 2 && rows.iter().all(|s| s.chars().any(|c| c.is_ascii_digit())) {
            let start = words(unit);
            let end = words(source);
            let Some((before, after)) = body.split_once(&start) else {
                return;
            };
            let Some((old, _)) = after.split_once(&end) else {
                return;
            };
            // The scorer can retain just one label joined directly to its value.
            let compact = |s: &str| s.split_whitespace().collect::<String>();
            let previous = compact(old);
            if previous.is_empty() || rows.iter().any(|r| compact(r) == previous) {
                let pos = before.len() + start.len();
                body.replace_range(
                    pos..pos + old.len(),
                    &format!("\n\n{}\n\n", rows.join("\n")),
                );
            }
        }
    }
}

// A selected title can be followed by a subtitle and a flattened legend.
// Replace only the recognized heading fragments, preserving the source.
fn percentage_chart(n: ElementRef, body: &mut String) {
    let parts: Vec<_> = n.child_elements().collect();
    let [title, subtitle, legend @ .., grid, source] = parts.as_slice() else {
        return;
    };
    if legend.len() > 1
        || source.value().name() != "figcaption"
        || !grid.attr("style").is_some_and(|s| s.contains("flex"))
        || n.descendent_elements().any(|e| e.value().name() == "a")
    {
        return;
    }
    let heading = words(*title);
    if heading.chars().count() < 12 || body.matches(&heading).count() != 1 {
        return;
    }
    let Some((before, rest)) = body.split_once(&heading) else {
        return;
    };
    if !before.is_empty() && !before.ends_with("\n\n") {
        return;
    }
    let rows: Vec<_> = grid.child_elements().map(words).collect();
    if rows.len() < 2
        || rows.iter().any(|r| {
            !r.contains('%')
                || !r.chars().any(char::is_alphabetic)
                || !r.chars().any(|c| c.is_ascii_digit())
                || body.contains(r)
        })
    {
        return;
    }
    let mut tail = rest;
    let mut details = Vec::new();
    for item in std::iter::once(subtitle).chain(legend) {
        let flat = normalize(&item.text().collect::<String>());
        if let Some(next) = tail.strip_prefix(&format!("\n\n{flat}")) {
            tail = next;
        }
        details.push(words(*item));
    }
    if !tail.starts_with(&format!("\n\n{}", words(*source))) {
        return;
    }
    details.push(rows.join("\n"));
    let start = before.len() + heading.len();
    body.replace_range(
        start..body.len() - tail.len(),
        &format!("\n\n{}", details.join("\n\n")),
    );
}

// Some calculators publish their default inputs and computed total as
// static text. Never flatten the surrounding widgets or embedded adverts.
fn static_total(total: ElementRef, body: &mut String) {
    let Some(panel) = total.parent().and_then(ElementRef::wrap) else {
        return;
    };
    let parts: Vec<_> = panel.child_elements().collect();
    let Some(index) = parts.iter().position(|e| *e == total) else {
        return;
    };
    if index < 3
        || index + 1 >= parts.len()
        || !visible(total)
        || total
            .child_elements()
            .next()
            .is_none_or(|e| e.value().name() != "strong")
    {
        return;
    }
    let label = parts[index - 1];
    let note = parts[parts.len() - 1];
    if [label, note]
        .iter()
        .any(|e| e.value().name() != "p" || !visible(*e))
    {
        return;
    }
    let anchor = format!("{}\n\n{}", words(label), words(note));
    let amount = words(total);
    if body.matches(&anchor).count() != 1
        || body.contains(&amount)
        || !amount.chars().any(|c| c.is_ascii_digit())
    {
        return;
    }
    let mut rows = Vec::new();
    for row in &parts[..index - 1] {
        let mut fields = row.child_elements();
        if !visible(*row)
            || fields.next().is_none_or(|e| e.value().name() != "label")
            || !fields.all(|e| e.value().name() == "strong")
            || !row
                .descendent_elements()
                .filter(|e| e != row)
                .all(|e| matches!(e.value().name(), "label" | "strong"))
        {
            return;
        }
        let value = words(*row);
        if !value.chars().any(|c| c.is_ascii_digit()) || body.contains(&value) {
            return;
        }
        rows.push(value);
    }
    *body = body.replacen(
        &anchor,
        &format!(
            "{}\n\n{}\n\n{}\n\n{}",
            rows.join("\n"),
            words(label),
            amount,
            words(note)
        ),
        1,
    );
}

// A footnote is not part of the reported number. Drop the marker before
// link scoring so a short note survives and "2031." plus "8" stays "2031.".
pub(super) fn table_citation(
    marker: ElementRef,
    block: Option<&super::Block>,
    prior: Option<&super::Passage>,
    page: &super::layout_recovery::Page,
) -> Option<()> {
    let block = block.filter(|b| b.chart_row && b.paragraph_tag && b.article.is_some())?;
    let note = marker.parent().and_then(ElementRef::wrap)?;
    let prefix = block.text.raw().trim_end();
    let mut children = marker.child_elements();
    let link = children.next()?;
    let label = words(link);
    if note.id() != block.id
        || block.linked != 0
        || !prefix.ends_with(super::SENTENCE_ENDS)
        || !prefix.contains(char::is_alphabetic)
        || marker
            .next_siblings()
            .any(|n| n.value().as_text().is_none_or(|t| !t.trim().is_empty()))
        || link.value().name() != "a"
        || children.next().is_some()
        || link.attr("href")?.strip_prefix('#')?.trim().is_empty()
        || label.is_empty()
        || !label.bytes().all(|b| b.is_ascii_digit())
        || words(marker) != label
        || super::story_focus::joined_digits(note)
    {
        return None;
    }
    let figure = note.parent().and_then(ElementRef::wrap)?;
    let grid = note.prev_siblings().find_map(ElementRef::wrap)?;
    if figure.value().name() != "figure"
        || prior?.id != grid.id()
        || !grid.descendent_elements().any(|n| {
            n.value().name() == "table"
                && n.attr("role")
                    .is_none_or(|v| v.eq_ignore_ascii_case("table"))
        })
    {
        return None;
    }
    let region: Vec<_> = figure
        .descendent_elements()
        .filter(|n| *n != marker)
        .collect();
    (!super::collections_report::disputed_widget(marker, page.url)
        && region.iter().all(|&e| {
            !super::story_focus::foreign_report(e, page.url)
                && !id_or_class(e).any(|s| super::WIDGET.is_match(s))
        })
        && super::visible_rows(figure, region, page)
        && page.permits_recovery())
    .then_some(())
}

fn figure(n: ElementRef, body: &mut String) {
    if n.attr("aria-label").is_some()
        || n.child_elements()
            .next()
            .is_some_and(|e| e.value().name() == "svg")
    {
        chart(n, body);
    }

    if !visible(n) {
        return;
    }
    if n.value().classes().any(|s| s.ends_with("-data-chart")) {
        percentage_chart(n, body);
        return;
    }
    let mut children = n.child_elements();
    let Some(first) = children.next() else { return };
    let anchor = words(first);
    if !body.contains(&anchor) {
        return;
    }
    match first.value().name() {
        "figcaption" => {
            if let Some(table) = children.next().and_then(|c| {
                c.descendent_elements()
                    .find(|e| e.value().name() == "table")
            }) {
                let rows: Vec<_> = table
                    .descendent_elements()
                    .filter(|e| e.value().name() == "tr")
                    .map(words)
                    .collect();
                if rows.len() >= 2 && !rows.iter().any(|r| body.contains(r)) {
                    insert(body, &anchor, &rows.join("\n"));
                }
            }
        }
        "strong" => {
            let mut parts: Vec<_> = children.collect();
            let Some(caption) = parts.pop().filter(|c| c.value().name() == "figcaption") else {
                return;
            };
            if !body.contains(&format!("{anchor}\n\n{}", words(caption)))
                || !parts
                    .iter()
                    .any(|e| e.attr("style").is_some_and(|s| s.contains("flex")))
            {
                return;
            }
            let data = parts.into_iter().map(words).collect::<Vec<_>>().join("\n");
            if data.chars().any(|c| c.is_ascii_digit()) {
                insert(body, &anchor, &data);
            }
        }
        _ => {}
    }
}

pub(super) fn restore(doc: &Html, body: &mut String) {
    static REPORTS: LazyLock<Selector> = LazyLock::new(|| {
        Selector::parse("article .hd-body-html table, .blogContent > .asset-outlook-inline, main [data-testid='quote-hdr'], main table.list-table, .accordion, .article-content > .oil-matrix .oil-matrix__panel.is-active").unwrap()
    });
    for n in doc.select(&REPORTS) {
        if named(n, "asset-outlook-inline") {
            inline_quote(n, body)
        } else if n.attr("data-testid") == Some("quote-hdr") {
            quote_header(n, body)
        } else if named(n, "list-table") {
            fund_table(n, body)
        } else if n.value().name() == "table" {
            rate_table(n, body)
        } else if named(n, "accordion") {
            roster(n, body)
        } else {
            fuel_table(n, doc, body)
        }
    }
    static CONTEXT: LazyLock<Selector> = LazyLock::new(|| {
        Selector::parse("article .sheet-wrapper, article .wysiwyg-content > article.product-box, article > section.article-body > .rich-text, h1, .field-item > div > p + div[style]").unwrap()
    });
    for n in doc.select(&CONTEXT) {
        if safe_context(n) {
            context(n, body);
        }
    }
    static BLOCKS: LazyLock<Selector> = LazyLock::new(|| {
        Selector::parse("article figure, article .entry-content > div > h1, article img[data-caption], div[class*='td-paragraph-padding-'] > h3, article .table-caption, aside [data-pane].is-on").unwrap()
    });
    for n in doc.select(&BLOCKS) {
        // A repeated caption is not evidence that a sidebar belongs to the story.
        // Only the ownership panel branch may use its immediate aside parent.
        let editorial =
            matches!(n.value().name(), "figure" | "h1" | "h3" | "img") || named(n, "table-caption");
        if n.ancestors().filter_map(ElementRef::wrap).any(|a| {
            if n.value().name() == "img"
                && a.attr("class") == Some("wrapper wrapper--with-ads")
                && a.attr("id").is_none()
                && !hidden_control(a)
                && !access_marker(a)
                && !supplemental(a)
                && a.value().name() == "div"
            {
                return false;
            }
            blocked(a)
                || (a.value().name() == "aside"
                    && (editorial || n.parent().is_none_or(|p| p.id() != a.id())))
        }) {
            continue;
        }
        if n.value().name() == "h1" {
            static_total(n, body);
        } else if n.value().name() == "h3" && !named(n, "table-caption") {
            let value = words(n);
            if !excluded_callout(n)
                && visible(n)
                && value.contains('%')
                && value.chars().count() > 35
            {
                if let Some(anchor) = n.parent().and_then(ElementRef::wrap).and_then(preceding) {
                    insert(body, &anchor, &value)
                }
            }
        } else if n.value().name() == "img" {
            let Some(wrapper) = n.parent().and_then(ElementRef::wrap) else {
                continue;
            };
            let caption = normalize(n.attr("data-caption").unwrap_or_default());
            if !visible(n)
                || caption.len() < 30
                || body.contains(&caption)
                || !super::next_element(wrapper).is_some_and(|c| {
                    c.child_elements()
                        .any(|p| p.value().name() == "p" && visible(c) && words(p) == caption)
                })
            {
                continue;
            }
            if let Some(prose) = n
                .ancestors()
                .filter_map(ElementRef::wrap)
                .take_while(|e| e.value().name() != "article")
                .flat_map(|e| e.next_siblings().filter_map(ElementRef::wrap))
                .find(|e| named(*e, "prose"))
            {
                if let Some(lead) = prose
                    .child_elements()
                    .find(|p| p.value().name() == "p")
                    .map(|p| {
                        normalize(
                            &p.text()
                                .next()
                                .unwrap_or_default()
                                .chars()
                                .take(120)
                                .collect::<String>(),
                        )
                    })
                {
                    if lead.len() > 40 && body.matches(&lead).count() == 1 {
                        *body = body.replacen(&lead, &format!("{caption}\n\n{lead}"), 1)
                    }
                }
            }
        } else if n.value().name() == "figure" {
            figure(n, body);
        } else if named(n, "table-caption") {
            let mut prev = n.prev_siblings().filter_map(ElementRef::wrap);
            let Some(grid) = prev
                .next()
                .filter(|g| visible(*g) && g.child_elements().count() >= 2)
            else {
                continue;
            };
            let Some(lead) = prev.next().filter(|p| p.value().name() == "p") else {
                continue;
            };
            let rows: Vec<_> = grid.child_elements().map(words).collect();
            if visible(n)
                && rows
                    .iter()
                    .all(|r| r.chars().any(|c| c.is_ascii_digit()) && !body.contains(r))
            {
                let mut data = rows.join("\n");
                let caption = words(n);
                if !body.contains(&caption) {
                    data.push_str(&format!("\n{caption}"));
                }
                insert(body, &normalize(&lead.text().collect::<String>()), &data);
            }
        } else if visible(n) && n.descendent_elements().any(|c| c.value().name() == "table") {
            // Only the active panel of an inline chart for an entity named in the story.
            let Some(card) = n
                .parent()
                .and_then(ElementRef::wrap)
                .filter(|a| a.value().name() == "aside")
            else {
                continue;
            };
            let Some(company) = card
                .child_elements()
                .nth(1)
                .filter(|c| visible(*c))
                .map(words)
            else {
                continue;
            };
            if company.len() < 15 || !company.contains(':') || body.matches(&company).count() != 1 {
                continue;
            }
            let Some(lead) = body
                .split("\n\n")
                .find(|p| p.starts_with(&company))
                .map(str::to_owned)
            else {
                continue;
            };
            let data = card
                .child_elements()
                .skip(2)
                .take_while(|e| e.attr("role") != Some("tablist") && e.attr("data-pane").is_none())
                .filter(|e| visible(*e))
                .chain([n])
                .map(words)
                .collect::<Vec<_>>()
                .join("\n");
            insert(body, &lead, &data);
        }
    }
}

fn safe_context(n: ElementRef) -> bool {
    if !visible(n) || n.descendent_elements().any(super::unrelated_detail) {
        return false;
    }
    n.ancestors().filter_map(ElementRef::wrap).all(|a| {
        if super::unrelated_detail(a) {
            return false;
        }
        if !blocked(a) {
            return true;
        }
        // The editor disables automatic ads around a comparison article.
        // Require the same corroboration as primary paragraph selection.
        named(n, "product-box")
            && a.value().name() == "div"
            && named(a, "wysiwyg-content")
            && !supplemental(a)
            && named(a, "disable-auto-google-ads")
            && id_or_class(a)
                .flat_map(str::split_ascii_whitespace)
                .all(|token| {
                    !RESTRICTED.is_match(token)
                        && (!NOISE.is_match(token) || token == "disable-auto-google-ads")
                })
            && super::story_column(a, "disable-auto-google-ads")
    })
}

// Require a selected anchor for each layout and exclude linked data.
fn context(n: ElementRef, body: &mut String) {
    let plain = |e: ElementRef| !e.descendent_elements().any(|x| x.value().name() == "a");
    let numeric = |s: &str| s.chars().any(|c| c.is_ascii_digit());
    if named(n, "sheet-wrapper") {
        let Some(intro) = n
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|a| named(*a, "chapter"))
            .and_then(|a| a.prev_siblings().find_map(ElementRef::wrap))
            .filter(|e| named(*e, "intro"))
            .and_then(|a| a.child_elements().next())
            .filter(|e| e.value().name() == "h2" && visible(*e))
        else {
            return;
        };
        if !plain(n) {
            return;
        }
        let rows: Vec<_> = n
            .descendent_elements()
            .filter(|e| e.value().name() == "tr")
            .map(words)
            .filter(|r| !r.is_empty())
            .collect();
        if (3..=100).contains(&rows.len())
            && rows.iter().filter(|r| numeric(r)).count() >= 3
            && rows.last().is_some_and(|r| !body.contains(r))
        {
            insert(body, &words(intro), &rows.join("\n"));
        }
    } else if named(n, "product-box") {
        if n.prev_siblings()
            .find_map(ElementRef::wrap)
            .is_some_and(|e| named(e, "product-box"))
        {
            return;
        }
        let Some(anchor) = n
            .prev_siblings()
            .filter_map(ElementRef::wrap)
            .take(2)
            .find(|e| e.value().name() == "p" && visible(*e))
            .map(words)
        else {
            return;
        };
        let reviews: Vec<_> = std::iter::once(n)
            .chain(
                n.next_siblings()
                    .filter_map(ElementRef::wrap)
                    .take_while(|e| named(*e, "product-box")),
            )
            .filter(|e| {
                safe_context(*e)
                    && plain(*e)
                    && e.descendent_elements()
                        .any(|x| named(x, "product-box__pros-cons"))
                    && e.descendent_elements()
                        .any(|x| x.value().name() == "p" && words(x).len() > 120)
                    && e.child_elements()
                        .next()
                        .is_some_and(|x| x.value().name() == "h3" && body.contains(&words(x)))
            })
            .map(words)
            .filter(|s| s.contains('%') && !body.contains(s))
            .collect();
        if reviews.len() >= 2 {
            insert(body, &anchor, &reviews.join("\n\n"))
        }
    } else if named(n, "rich-text") {
        if !plain(n) || !n.child_elements().all(|e| e.value().name() == "p") {
            return;
        }
        let rows: Vec<_> = n
            .child_elements()
            .map(|e| normalize(&e.text().collect::<String>()))
            .collect();
        if rows.len() >= 3
            && rows.iter().all(|s| !body.contains(s))
            && n.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|section| {
                    section
                        .next_siblings()
                        .filter_map(ElementRef::wrap)
                        .take(2)
                        .find(|e| named(*e, "article-body"))
                        .and_then(|e| e.descendent_elements().find(|p| p.value().name() == "p"))
                        .is_some_and(|p| {
                            visible(p)
                                && words(p).len() > 40
                                && body.starts_with(&normalize(&p.text().collect::<String>()))
                        })
                })
        {
            body.insert_str(0, &format!("{}\n\n", rows.join("\n\n")));
        }
    } else if n.value().name() == "h1" {
        let title = words(n);
        let Some((company, _)) = title.split_once(" Share Price") else {
            return;
        };
        if company.len() < 6 || !body.starts_with(company) {
            return;
        }
        // Use only the closest heading container with quote data.
        let quote = |x: &ElementRef| x.value().name() == "p" || named(*x, "stock_prices");
        let Some(panel) = n
            .ancestors()
            .filter_map(ElementRef::wrap)
            .take(6)
            .take_while(|a| !matches!(a.value().name(), "main" | "body" | "html"))
            .find(|a| a.descendent_elements().any(|x| quote(&x)))
        else {
            return;
        };
        for e in panel.descendent_elements().filter(quote) {
            if !safe_context(e) || !plain(e) {
                continue;
            }
            let mut data = words(e);
            if named(e, "stock_prices") {
                for scale in e
                    .next_siblings()
                    .filter_map(ElementRef::wrap)
                    .take(2)
                    .take_while(|a| named(*a, "scalewrp") && safe_context(*a) && plain(*a))
                {
                    let values = scale
                        .child_elements()
                        .find(|child| named(*child, "scalepwrap"))
                        .unwrap_or(scale);
                    data.push(' ');
                    data.push_str(&words(values));
                }
            }
            if ((data.starts_with(&format!("{company} share price today"))
                && data.contains('%')
                && body.contains("Financial Highlights"))
                || (data.starts_with("Open Price ")
                    && data.contains("Weeks Range")
                    && body.contains("previous close price")))
                && data.len() < 800
                && numeric(&data)
                && !body.contains(&data)
            {
                body.insert_str(0, &format!("{data}\n\n"));
                return;
            }
        }
    } else if let Some(anchor) = preceding(n) {
        if !plain(n)
            || n.descendent_elements()
                .filter(|x| x.attr("style").is_some_and(|s| s.contains("display:flex")))
                .count()
                < 2
        {
            return;
        }
        let rows: Vec<_> = n.child_elements().map(words).collect();
        if (3..=30).contains(&rows.len())
            && rows
                .iter()
                .filter(|s| numeric(s) && !body.contains(*s))
                .count()
                >= 3
        {
            insert(body, &anchor, &rows.join("\n"));
        }
    }
}

// Animated quotes include a shadow template with separate spans for every
// digit. Only the direct textual fallback represents the complete amount.
fn quote_header(header: ElementRef, body: &mut String) {
    let Some(title) = header
        .descendent_elements()
        .find(|a| a.value().name() == "h1" && safe_context(*a))
        .map(words)
    else {
        return;
    };
    let Some((company, symbol)) = title.strip_suffix(')').and_then(|s| s.rsplit_once(" (")) else {
        return;
    };
    if symbol.is_empty()
        || !(body.starts_with(company) || body.split_whitespace().any(|w| w == symbol))
    {
        return;
    }
    let mut data = vec![title];
    for key in ["qsp-price", "qsp-price-change", "qsp-price-change-percent"] {
        let Some(value) = header
            .descendent_elements()
            .find(|a| a.attr("data-testid") == Some(key))
            .and_then(|e| {
                e.child_elements()
                    .find(|c| c.value().name() == "number-flow-svelte")
            })
            .and_then(|e| {
                e.child_elements()
                    .find(|c| c.value().name() == "span" && safe_context(*c))
            })
            .map(words)
            .filter(|s| {
                s.len() < 50
                    && s.chars().any(|c| c.is_ascii_digit())
                    && !s.chars().any(char::is_alphabetic)
            })
        else {
            return;
        };
        data.push(value)
    }
    let Some(time) = header
        .descendent_elements()
        .find(|e| named(*e, "marketTimeNotice") && safe_context(*e))
        .map(words)
        .filter(|s| s.contains(':') && s.len() < 160)
    else {
        return;
    };
    if !body.contains(&time) && !body.contains(&data[1]) {
        body.insert_str(0, &format!("{}\n{time}\n\n", data.join(" ")));
    }
}

fn fund_table(table: ElementRef, body: &mut String) {
    let Some(anchor) = table
        .parent()
        .and_then(ElementRef::wrap)
        .and_then(preceding)
        .filter(|s| body.contains(s))
    else {
        return;
    };
    // Sort controls wrap the column names. Require the measured fields
    // in DOM order, and never read button content or the action column.
    let fields: Vec<_> = table
        .descendent_elements()
        .filter_map(|e| e.attr("data-sort"))
        .take(4)
        .collect();
    if fields != ["ter", "size", "ytd", "holders"] {
        return;
    }
    let mut rows = Vec::new();
    for tr in table
        .descendent_elements()
        .filter(|e| e.attr("data-s-ytd").is_some() && e.attr("data-s-ter").is_some())
        .take(100)
    {
        let mut cells = tr.child_elements();
        let Some(name) = cells
            .next()
            .and_then(|th| th.child_elements().next())
            .filter(|a| a.value().name() == "a" && safe_context(*a))
            .map(words)
        else {
            continue;
        };
        // Omit the action column. The decorative arrow preceding the return
        // has aria-hidden=true and the sign is present in the text itself.
        let values: Vec<_> = cells
            .take(4)
            .filter(|x| named(*x, "num") && !blocked(*x) && !super::unrelated_detail(*x))
            .filter_map(|x| {
                if safe_context(x) {
                    return Some(words(x));
                }
                let movement = x.child_elements().next()?;
                if !named(movement, "ee-move")
                    || blocked(movement)
                    || super::unrelated_detail(movement)
                    || !movement.child_elements().all(|g| {
                        g.attr("aria-hidden") == Some("true") && named(g, "ee-move__glyph")
                    })
                {
                    return None;
                }
                Some(normalize(
                    &movement
                        .children()
                        .filter_map(|c| c.value().as_text().map(|s| &**s))
                        .collect::<String>(),
                ))
            })
            .collect();
        if values.len() == 4
            && values[0].contains('%')
            && values[2].contains('%')
            && !body.contains(&name)
        {
            rows.push(format!("{name} {}", values.join(" ")))
        }
    }
    if rows.len() >= 2 {
        insert(
            body,
            &anchor,
            &format!("ETF | TER | Fund size | YTD | Holders\n{}", rows.join("\n")),
        )
    }
}

fn roster(n: ElementRef, body: &mut String) {
    let Some(anchor) = n
        .ancestors()
        .filter_map(ElementRef::wrap)
        .take(3)
        .find_map(preceding)
        .filter(|s| body.ends_with(s))
    else {
        return;
    };
    let mut sections = Vec::new();
    for panel in n
        .child_elements()
        .filter(|e| named(*e, "accordion-section"))
    {
        let Some(title) = panel
            .child_elements()
            .next()
            .filter(|e| named(*e, "accordion-section-title") && safe_context(*e))
        else {
            continue;
        };
        let Some(detail) = panel
            .descendent_elements()
            .find(|e| named(*e, "detail-text") && safe_context(*e))
        else {
            continue;
        };
        let members: Vec<_> = detail
            .descendent_elements()
            .filter(|e| {
                e.value().name() == "li" && e.child_elements().any(|i| i.value().name() == "i")
            })
            .map(|e| normalize(&e.text().collect::<String>()))
            .collect();
        if members.len() >= 3
            && members
                .iter()
                .all(|s| s.len() > 20 && s.contains(['–', '-']) && !body.contains(s))
        {
            sections.push(format!("{}\n{}", words(title), members.join("\n")))
        }
    }
    if sections.len() >= 2 {
        insert(body, &anchor, &sections.join("\n\n"))
    }
}

fn fuel_table(panel: ElementRef, doc: &Html, body: &mut String) {
    let Some(matrix) = panel.parent().and_then(ElementRef::wrap) else {
        return;
    };
    let Some(anchor) = matrix
        .child_elements()
        .find(|e| named(*e, "oil-matrix__article-head") && safe_context(*e))
        .and_then(|e| e.child_elements().last())
        .map(words)
    else {
        return;
    };
    let labels: Vec<_> = panel
        .descendent_elements()
        .filter(|e| named(*e, "oil-type-img") && safe_context(*e))
        .filter_map(|e| e.attr("alt"))
        .collect();
    if !(3..=20).contains(&labels.len()) {
        return;
    }
    let mut rows = vec![labels.join(" | ")];
    for col in panel
        .descendent_elements()
        .filter(|e| named(*e, "oil-matrix__brand-col"))
    {
        let Some(brand) = col
            .descendent_elements()
            .find(|e| named(*e, "oil-matrix__brand-logo") && safe_context(*e))
            .and_then(|e| e.attr("alt"))
        else {
            continue;
        };
        let values: Vec<_> = col
            .child_elements()
            .filter(|e| named(*e, "oil-matrix__slot--price"))
            .map(|e| {
                e.descendent_elements()
                    .find(|x| named(*x, "oil-matrix__price") && safe_context(*x))
                    .map(words)
                    .unwrap_or_else(|| "-".to_owned())
            })
            .collect();
        if values.len() == labels.len()
            && values
                .iter()
                .filter(|s| body.contains(*s) && s.len() > 3)
                .count()
                >= 2
        {
            rows.push(format!("{brand} | {}", values.join(" | ")));
        }
    }
    if rows.len() > 2 {
        insert(body, &anchor, &rows.join("\n"))
    }
    let Some(end) = matrix
        .next_siblings()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "ul")
        .and_then(super::next_element)
        .filter(|e| e.value().name() == "p" && safe_context(*e))
        .map(words)
    else {
        return;
    };
    static SIDEBAR: LazyLock<Selector> = LazyLock::new(|| {
        Selector::parse(".widget--sticky__item .wealth-crypto__header-title").unwrap()
    });
    for widget in doc.select(&SIDEBAR) {
        let start = format!("{end}\n\n{}", words(widget));
        if let Some(at) = body.find(&start) {
            body.truncate(at + end.len());
            break;
        }
    }
}

// The current quote and the forecast are separate siblings. Read only the
// visible header when the selected heading identifies the asset.
fn inline_quote(n: ElementRef, body: &mut String) {
    let Some(anchor) = preceding(n) else { return };
    let Some(header) = n
        .descendent_elements()
        .find(|e| named(*e, "outlook-box-header") && safe_context(*e))
    else {
        return;
    };
    let field = |key: &str| {
        header
            .descendent_elements()
            .find(|e| named(*e, key))
            .map(words)
    };
    let (Some(name), Some(symbol), Some(price)) = (
        field("asset-name"),
        field("asset-shortname"),
        field("box-price-value"),
    ) else {
        return;
    };
    if !name
        .split_whitespace()
        .any(|w| w.chars().count() >= 4 && anchor.contains(w))
        || !name.contains(&symbol)
        || symbol.is_empty()
        || !symbol
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '.')
        || price.len() > 40
        || !price.contains(['$', '€', '£', '¥'])
        || !price.chars().any(|c| c.is_ascii_digit())
        || body.contains(&price)
    {
        return;
    }
    insert(body, &anchor, &format!("{name} {price}"));
}

// A table of percentages can be nested several levels below the paragraph
// introducing it. Never duplicate tables already retained as individual cells.
fn rate_table(table: ElementRef, body: &mut String) {
    if !safe_context(table) || table.descendent_elements().any(|e| e.value().name() == "a") {
        return;
    }
    let Some(anchor) = table
        .ancestors()
        .filter_map(ElementRef::wrap)
        .take_while(|a| !named(*a, "hd-body-html"))
        .find_map(preceding)
        .filter(|s| s.len() > 60)
    else {
        return;
    };
    let mut rows = Vec::new();
    for row in table
        .descendent_elements()
        .filter(|e| e.value().name() == "tr")
    {
        let cells: Vec<_> = row.child_elements().collect();
        let tag = if rows.is_empty() { "th" } else { "td" };
        if cells.len() != 2 || cells.iter().any(|e| e.value().name() != tag) {
            return;
        }
        let label = words(cells[0]);
        let value = words(cells[1]);
        if label.is_empty()
            || value.is_empty()
            || (!rows.is_empty()
                && (body.contains(&label) || !value.chars().any(|c| c.is_ascii_digit())))
        {
            return;
        }
        rows.push(format!("{label} | {value}"));
    }
    if (3..=24).contains(&rows.len()) && rows.iter().filter(|s| s.contains('%')).count() >= 2 {
        insert(body, &anchor, &rows.join("\n"));
    }
}

// Axis labels and chart ticks are not prose. A timestamp corroborated by the
// figure caption can identify a snapshot annotation with its sampling interval.
fn snapshot(figure: ElementRef, svg: ElementRef, anchor: &str, body: &mut String) {
    static STAMP: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}").unwrap()
    });
    let Some(caption) = figure
        .child_elements()
        .find(|e| e.value().name() == "figcaption")
        .map(words)
    else {
        return;
    };
    let Some(stamp) = STAMP.find(&caption) else {
        return;
    };
    if !safe_context(figure) || body.contains(stamp.as_str()) {
        return;
    }
    if let Some(note) = svg
        .descendent_elements()
        .filter(|e| e.value().name() == "text")
        .map(words)
        .find(|s| {
            s.len() < 220
                && s.split_once(stamp.as_str()).is_some_and(|(_, tail)| {
                    tail.contains(':') && tail.chars().any(|c| c.is_ascii_digit())
                })
        })
    {
        insert(body, anchor, &note)
    }
}

// Layout hints on the document itself include breadcrumb and ad themes.
// Preserve access checks there, and reject noise on the content wrappers.
fn detail_context(n: ElementRef) -> bool {
    visible(n)
        && !n.descendent_elements().any(super::unrelated_detail)
        && n.ancestors().filter_map(ElementRef::wrap).all(|a| {
            !super::unrelated_detail(a)
                && (!blocked(a)
                    || (matches!(a.value().name(), "body" | "html")
                        && !id_or_class(a).any(|v| RESTRICTED.is_match(v))))
        })
}

// Only restore data anchored to a unique, selected passage. These layouts
// place editorial facts outside the paragraphs scored as regular prose.
pub(super) fn restore_details(doc: &Html, body: &mut String) {
    static DETAILS: LazyLock<Selector> = LazyLock::new(|| {
        Selector::parse("article > h1 + p.article-summary, .postie-post p + div > span.strong, .ck-editor table + div > span.ckeCaption, p + ul, section > p.story-contents__font-paragraph[itemprop=description]").unwrap()
    });
    for n in doc.select(&DETAILS) {
        if !detail_context(n) {
            continue;
        }
        fn prev(x: ElementRef) -> Option<ElementRef> {
            x.prev_siblings().find_map(ElementRef::wrap)
        }
        match n.value().name() {
            "ul" => {
                let Some(intro) = prev(n) else { continue };
                let anchor = words(intro);
                if !anchor.ends_with(':')
                    || !body.contains(&anchor)
                    || !detail_context(intro)
                    || n.descendent_elements()
                        .any(|e| !matches!(e.value().name(), "ul" | "li" | "p" | "strong"))
                {
                    continue;
                }
                let mut rows = Vec::new();
                for li in n.child_elements() {
                    let Some(p) = li.child_elements().next() else {
                        break;
                    };
                    let Some(label) = p.child_elements().next() else {
                        break;
                    };
                    if li.value().name() != "li"
                        || p.value().name() != "p"
                        || label.value().name() != "strong"
                        || !words(label).ends_with(':')
                        || li.child_elements().count() != 1
                        || p.child_elements().count() != 1
                    {
                        break;
                    }
                    let row = words(p);
                    if row.chars().count() < 20 || body.contains(&row) {
                        break;
                    }
                    rows.push(row);
                }
                if rows.len() >= 2 && rows.len() == n.child_elements().count() {
                    insert(body, &anchor, &rows.join("\n\n"))
                }
            }
            "span" if n.child_elements().next().is_none() => {
                let Some(parent) = n.parent().and_then(ElementRef::wrap) else {
                    continue;
                };
                let Some(before) = prev(parent) else { continue };
                let value = words(n);
                if !value.chars().any(|c| c.is_ascii_digit())
                    || parent.child_elements().count() != 1
                    || value.len() > 320
                {
                    continue;
                }
                if named(n, "ckeCaption") && value.starts_with('*') {
                    if let Some(row) = before
                        .descendent_elements()
                        .filter(|e| e.value().name() == "tr")
                        .last()
                    {
                        let cells: Vec<_> = row.child_elements().map(words).collect();
                        if cells.len() >= 3 && detail_context(row) {
                            insert(body, &cells.join("\n\n"), &value)
                        }
                    }
                } else if named(n, "strong")
                    && detail_context(before)
                    && body.starts_with(&words(before))
                    && value.split_whitespace().any(|s| {
                        s.len() == 4 && s.parse::<u16>().is_ok_and(|y| (1900..2200).contains(&y))
                    })
                {
                    insert(body, &words(before), &value)
                }
            }
            "p" if named(n, "article-summary") && n.child_elements().next().is_none() => {
                let value = words(n);
                if let Some(lead) = n
                    .next_siblings()
                    .filter_map(ElementRef::wrap)
                    .find(|e| named(*e, "prose"))
                    .and_then(|x| x.child_elements().next())
                {
                    if lead.value().name() == "p"
                        && detail_context(lead)
                        && words(lead).len() > 40
                        && body.starts_with(&words(lead))
                        && value.contains('%')
                        && !body.contains(&value)
                    {
                        body.insert_str(0, &format!("{value}\n\n"))
                    }
                }
            }
            "p" if named(n, "story-contents__font-paragraph") => {
                let Some(link) = n.child_elements().next() else {
                    continue;
                };
                if link.value().name() != "a"
                    || link.attr("itemprop") != Some("url")
                    || n.child_elements().count() != 1
                    || link.child_elements().next().is_some()
                    || !words(n).ends_with('.')
                    || words(n).len() <= words(link).len() + 10
                {
                    continue;
                }
                let Some(anchor) = n
                    .prev_siblings()
                    .filter_map(ElementRef::wrap)
                    .find(|e| e.value().name() == "p")
                else {
                    continue;
                };
                let Some(caption) = super::next_element(n)
                    .filter(|x| x.value().name() == "figure")
                    .and_then(|x| {
                        x.child_elements()
                            .find(|e| e.value().name() == "figcaption")
                    })
                else {
                    continue;
                };
                let left = words(anchor);
                if detail_context(anchor)
                    && detail_context(caption)
                    && body.contains(&format!("{left}\n\n{}", words(caption)))
                {
                    insert(body, &left, &words(n))
                }
            }
            _ => {}
        }
    }
}
