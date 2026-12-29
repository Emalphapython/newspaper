//! Rejoin short dates with already selected events in a two-column chronology.
//! Never let a list of dates choose the article or affect its publication date.
use super::{
    layout_recovery::Page, normalize, owner_layout, story_focus, ElementRef, Html, LazyLock,
    Passage, Regex, SENTENCE_ENDS,
};
use chrono::{Month, NaiveDate};

fn interval(s: &str) -> Option<(NaiveDate, NaiveDate)> {
    // Four-digit years, named months and explicit day ranges. Keep the
    // publisher's spelling in the output and compare calendar values only.
    static LABEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:([A-Za-z]+) (?:([0-9]{1,2})(?:[–-]([0-9]{1,2}))?, )?)?([1-9][0-9]{3})$")
            .unwrap()
    });
    if s.len() > 4 && s.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
        let date = ["%Y-%m-%d", "%Y年%m月%d日"]
            .into_iter()
            .find_map(|fmt| NaiveDate::parse_from_str(s, fmt).ok())?;
        return Some((date, date));
    }
    let c = LABEL.captures(s)?;
    let year = c[4].parse().ok()?;
    let name = c.get(1).map_or("Jan", |m| m.as_str());
    let month = name.parse::<Month>().ok()?.number_from_month();
    let first = c.get(2).map_or("1", |m| m.as_str());
    let day = |d: &str| NaiveDate::from_ymd_opt(year, month, d.parse().ok()?);
    let range = (day(first)?, day(c.get(3).map_or(first, |m| m.as_str()))?);
    (range.0 <= range.1).then_some(range)
}

// Discover the list from scored prose, not by searching all markup for dates.
// The first event has a date to its left and no preceding row.
pub(super) fn candidate<'a>(doc: &'a Html, passages: &[Passage]) -> Option<ElementRef<'a>> {
    let mut grids = passages.iter().filter_map(|p| {
        if p.article.is_none() || !p.unlinked || !p.sentence || p.score == 0 {
            return None;
        }
        let event = ElementRef::wrap(doc.tree.get(p.id)?)?;
        if !matches!(event.value().name(), "div" | "p") {
            return None;
        }
        let label = event.prev_siblings().find_map(ElementRef::wrap)?;
        if !matches!(label.value().name(), "div" | "time")
            || label.prev_siblings().any(|n| n.value().is_element())
        {
            return None;
        }
        let row = ElementRef::wrap(event.parent()?)?;
        if !matches!(row.value().name(), "div" | "li")
            || row.prev_siblings().any(|n| n.value().is_element())
        {
            return None;
        }
        interval(&plain(label)?)?;
        ElementRef::wrap(row.parent()?)
    });
    let list = grids.next()?;
    grids.next().is_none().then_some(list)
}

fn plain(n: ElementRef) -> Option<String> {
    let mut runs = n.text().filter(|s| !s.trim().is_empty());
    let text = runs.next()?;
    (text.len() <= 1024 && runs.next().is_none()).then(|| normalize(text))
}

fn disputed(n: ElementRef, url: &str) -> bool {
    static OTHER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)(?:^|[-_\s])(?:stale|archived?|deleted|withdrawn|old|superseded|expired|",
            r"removed|correction|outdated|unrelated|sidebar|sponsored)(?:$|[-_\s])"
        ))
        .unwrap()
    });
    static MASK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)clip|filter|overflow\s*:|position|transparent|transform|text-indent|",
            r"\border\s*:|reverse|font(?:-size)?\s*:\s*0|#[a-f0-9]{6}00\b"
        ))
        .unwrap()
    });
    owner_layout::disputed_report(n, url)
        || story_focus::ambiguous_inline(n)
        || n.attr("aria-label").is_some()
        || n.attr("itemprop") == Some("relatedLink")
        || matches!(
            n.attr("role"),
            Some("feed" | "comment" | "tabpanel" | "article")
        )
        || n.attr("data-url").is_some_and(|v| v != url)
        || n.attr("data-post-url").is_some_and(|v| v != url)
        || n.attr("data-href").is_some()
        || n.attr("data-sponsor").is_some()
        || n.attr("style").is_some_and(|s| MASK.is_match(s))
        || super::id_or_class(n).any(|s| super::NOISE.is_match(s) || OTHER.is_match(s))
        || n.value()
            .attrs()
            .any(|(k, v)| k.starts_with("data-") && (OTHER.is_match(k) || OTHER.is_match(v)))
}

// Only complete uninterrupted runs in the selected body are eligible.
// No sorting, new scoring evidence, or text from another article.
pub(super) fn restore(
    grid: ElementRef,
    page: &Page,
    body: &mut String,
    allowed: &dyn Fn() -> bool,
) -> Option<()> {
    static GENERATED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i):(?:before|after)\b[^{]*\{[^{}]*\bcontent\s*:").unwrap());
    let root = page.doc.root_element();
    let rows: Vec<_> = grid.child_elements().take(65).collect();
    let loose = |e: ElementRef| {
        e.children().any(|n| {
            !n.value().is_element() && n.value().as_text().is_none_or(|s| !s.trim().is_empty())
        })
    };
    if !(4..=64).contains(&rows.len())
        || loose(grid)
        || !matches!(grid.value().name(), "div" | "ul" | "ol" | "section")
    {
        return None;
    }
    let mut selected = Vec::new();
    let mut dated = Vec::new();
    let mut previous = None;
    let mut stamps = 0;
    for (i, row) in rows.iter().enumerate() {
        let mut cells = row.child_elements();
        let stamp = cells.next()?;
        let label = plain(stamp)?;
        let event = plain(cells.next()?)?;
        let (from, to) = interval(&label)?;
        if cells.next().is_some()
            || loose(*row)
            || stamp
                .descendent_elements()
                .filter_map(|n| n.attr("datetime"))
                .any(|s| interval(s) != Some((from, to)))
            || row.value().name() != rows[0].value().name()
            || previous.is_some_and(|last| last > from)
            || !event.starts_with(char::is_alphabetic)
            || !event.ends_with(SENTENCE_ENDS)
        {
            return None;
        }
        previous = Some(to);
        stamps += usize::from(label.len() > 4);
        dated.push(format!("{label} {event}"));
        // A single short inner event can fall below the block threshold.
        let short =
            i > 0 && i + 1 < rows.len() && selected.len() == i && event.chars().count() < 40;
        match body.matches(&event).take(2).count() {
            1 => selected.push(event),
            0 if short => (),
            _ => return None,
        }
    }
    // An inactive copy of the same report can have different dates.
    // Require the first event to identify its source uniquely in the DOM.
    let first = selected.first()?;
    if root
        .text()
        .filter(|s| s.len() >= first.len() && s.len() <= 4096 && normalize(s) == *first)
        .nth(1)
        .is_some()
    {
        return None;
    }
    let old = selected.join(if rows[0].value().name() == "li" {
        " "
    } else {
        "\n\n"
    });
    let (before, after) = body.split_once(&old)?;
    if stamps < 2
        || !before.ends_with("\n\n")
        || !after.starts_with("\n\n")
        || !allowed()
        || !page.permits_recovery()
    {
        return None;
    }
    // Adding an entirely absent event needs a stronger anchor than
    // prefixing already-selected prose: require its own selected heading.
    if selected.len() < rows.len() {
        let prev = grid
            .prev_siblings()
            .find(|n| !n.value().as_text().is_some_and(|s| s.trim().is_empty()))?;
        let section = ElementRef::wrap(prev)?;
        let h = section
            .descendent_elements()
            .find(|e| super::heading_tag(e.value().name()))?;
        if disputed(section, page.url)
            || disputed(h, page.url)
            || !before.ends_with(&format!("{}\n\n", plain(h)?))
        {
            return None;
        }
    }
    let mut region = grid.descendent_elements().take(512).collect::<Vec<_>>();
    let tags = [
        "div", "section", "ol", "ul", "li", "p", "strong", "b", "em", "span", "time",
    ];
    if region.len() == 512 || region.iter().any(|n| !tags.contains(&n.value().name())) {
        return None;
    }
    region.extend(grid.ancestors().filter_map(ElementRef::wrap));
    if region.iter().any(|n| disputed(*n, page.url))
        || root
            .descendent_elements()
            .filter(|n| n.value().name() == "article")
            .nth(1)
            .is_some()
        || owner_layout::styled_edit(root, &region)
        || root
            .descendent_elements()
            .any(|n| n.value().name() == "style" && n.text().any(|s| GENERATED.is_match(s)))
    {
        return None;
    }
    let at = before.len();
    body.replace_range(at..at + old.len(), &dated.join("\n\n"));
    Some(())
}
