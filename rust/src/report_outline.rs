use super::{named, ElementRef};

// An inactive table of contents may have more text than the active story.
pub(super) fn outline(list: ElementRef) -> bool {
    named(list, "toc-root")
        && list
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|p| p.attr("role") == Some("tabpanel"))
            .is_some_and(|p| !named(p, "active"))
        && list
            .child_elements()
            .filter(|li| {
                li.value().name() == "li" && li.child_elements().any(|e| e.value().name() == "ol")
            })
            .nth(1)
            .is_some()
}

// A filterable directory can follow the story in the same tab. Keep static
// tables and panels with additional reporting in the normal scoring path.
pub(super) fn directory_panel(panel: ElementRef) -> bool {
    if !panel
        .prev_siblings()
        .find_map(ElementRef::wrap)
        .is_some_and(|p| p.value().name() == "p")
        || !panel.parent().and_then(ElementRef::wrap).is_some_and(|p| {
            p.attr("role") == Some("tabpanel")
                && named(p, "active")
                && p.child_elements().any(|e| e.value().name() == "h1")
        })
    {
        return false;
    }
    let mut children = panel.child_elements();
    let (Some(label), Some(toolbar), Some(grid), None) = (
        children.next(),
        children.next(),
        children.next(),
        children.next(),
    ) else {
        return false;
    };
    label.value().name() == "p"
        && toolbar.value().name() == "div"
        && toolbar.attr("class").is_some_and(|c| {
            c.split_ascii_whitespace()
                .any(|token| token.ends_with("-toolbar"))
        })
        && grid.value().name() == "div"
        && toolbar
            .child_elements()
            .map(|e| e.value().name())
            .eq(["input", "select"])
        && grid
            .child_elements()
            .map(|e| e.value().name())
            .eq(["table"])
}

// A table of contents can tie otherwise independent panels to one story.
// Share the key only among the listed sections, leaving surrounding widgets out.
pub(super) fn section_key(doc: &super::Html, panel: ElementRef) -> Option<super::NodeId> {
    fn numbered(e: ElementRef) -> bool {
        e.attr("id").is_some_and(|id| id.parse::<u64>().is_ok())
            && matches!(e.value().name(), "div" | "section")
    }
    if !numbered(panel) {
        return None;
    }
    let group = panel.parent().and_then(ElementRef::wrap)?;
    let index = group.prev_siblings().take(8).find_map(ElementRef::wrap)?;
    if group.child_elements().nth(32).is_some() {
        return None;
    }
    let mut entries = index
        .descendent_elements()
        .take(128)
        .filter(|e| e.value().name() == "a");
    let mut sections = group.child_elements().filter(|s| numbered(*s));
    let first = sections.next()?;
    let second = sections.next()?;
    for section in [first, second].into_iter().chain(sections) {
        let link = entries.next()?;
        let heading = section
            .descendent_elements()
            .take(6)
            .find(|e| e.value().name() == "h2")?;
        let label = super::normalize(&link.text().collect::<String>());
        if link
            .attr("href")
            .is_some_and(|href| href.strip_prefix('#') != section.attr("id"))
            || super::embedded::conflicting_region(section, "")
            || label.is_empty()
            || label != super::normalize(&heading.text().collect::<String>())
        {
            return None;
        }
    }
    (entries.next().is_none()
        && super::open_graph(doc.root_element(), "og:type") == Some("article"))
    .then_some(first.id())
}

// A long feature may wrap every paragraph and crosshead in its own panel.
// Group only the column following the headline, never the next section.
pub(super) fn feature_column(column: ElementRef, block: &str) -> bool {
    let Some(section) = column
        .ancestors()
        .take(4)
        .filter_map(ElementRef::wrap)
        .find(|n| n.value().name() == "section")
    else {
        return false;
    };
    let Some(top) = section.prev_siblings().find_map(ElementRef::wrap) else {
        return false;
    };
    if top.value().name() != "section"
        || super::unrelated_detail(top)
        || !top
            .descendent_elements()
            .take(128)
            .any(|n| n.value().name() == "h1" && !super::unrelated_detail(n))
    {
        return false;
    }
    let item = format!("{block}__item");
    let mut paragraphs = 0;
    let mut headings = 0;
    for row in column.child_elements() {
        let mut children = row.child_elements();
        let Some(panel) = children.next().filter(|p| named(*p, &item)) else {
            return false;
        };
        if children.next().is_some() {
            return false;
        }
        for node in panel.child_elements().flat_map(|e| e.child_elements()) {
            match node.value().name() {
                "p" => paragraphs += 1,
                "h2" if node.child_elements().next().is_none() => headings += 1,
                "article" | "h1" | "h2" | "a" => return false,
                _ => (),
            }
        }
    }
    // Leave disputed copy to ordinary scoring. Already hidden widgets and
    // inline links must not prevent the surrounding story from joining.
    let empty = Default::default();
    headings >= 2
        && paragraphs >= 2
        && !column
            .descendent_elements()
            .chain(column.ancestors().filter_map(ElementRef::wrap))
            .any(|n| {
                (super::restricted_region(n)
                    || super::embedded::conflicting_labels(n, "")
                    || super::unrelated_detail(n))
                    && !super::hidden(n, true, &empty, false, false)
            })
}

// Some editors wrap every text run in a div, even punctuation after bold
// figures. Only join text-only runs immediately under the story heading.
pub(super) fn fragmented_paragraph(e: ElementRef, headings: &[ElementRef], url: &str) -> bool {
    let ([heading], Some(parent)) = (headings, e.parent().and_then(ElementRef::wrap)) else {
        return false;
    };
    let Some(header) = parent.prev_siblings().find_map(ElementRef::wrap) else {
        return false;
    };
    if !(header == *heading || heading.parent().is_some_and(|p| p.id() == header.id())) {
        return false;
    }
    let excluded = |part: ElementRef| {
        super::hidden_control(part)
            || super::embedded::conflicting_region(part, url)
            || matches!(part.value().name(), "menu" | "li" | "ul" | "ol")
            || matches!(part.attr("role"), Some("menu" | "navigation"))
    };
    if excluded(e)
        || e.ancestors().filter_map(ElementRef::wrap).any(excluded)
        || excluded(header)
        || excluded(*heading)
    {
        return false;
    }
    let run = |part: ElementRef| {
        part.value().name() == "div"
            && !excluded(part)
            && part.child_elements().next().is_none()
            && part.text().any(|t| !t.trim().is_empty())
    };
    let mut emphasized = false;
    let mut plain = false;
    for child in e.child_elements() {
        if run(child) {
            plain = true;
        } else if matches!(child.value().name(), "strong" | "em" | "b" | "i")
            && !excluded(child)
            && child.child_elements().any(run)
            && child.child_elements().all(run)
        {
            emphasized = true;
        } else {
            return false;
        }
    }
    plain && emphasized
}
