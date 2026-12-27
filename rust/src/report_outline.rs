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
