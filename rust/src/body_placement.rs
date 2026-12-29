use scraper::ElementRef;

// The two prose wrappers share a story. Keep the ad out of the passage
// stream even after the publisher has populated it with paragraphs.
pub(super) fn slot(e: ElementRef) -> bool {
    e.value().name() == "div"
        && super::data_attr(e, "data-ad-state").is_some()
        && e.value()
            .classes()
            .any(|c| c.starts_with("AdSlot_") || c == "ad-slot")
}

pub(super) fn split_section(e: ElementRef) -> bool {
    let mut children = e.child_elements();
    let prose = |d: ElementRef| {
        d.value().name() == "div"
            && matches!(
                d.attr("style"),
                Some("display:contents" | "display: contents;")
            )
            && d.child_elements()
                .filter(|p| p.value().name() == "p")
                .nth(1)
                .is_some()
    };
    children.next().is_some_and(prose)
        && children.next().is_some_and(slot)
        && children.next().is_some_and(prose)
        && children.next().is_none()
}
