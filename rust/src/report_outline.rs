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
