use crate::named;
use scraper::ElementRef;

// Device-specific ad placement hooks can share the editorial container.
// Limit this exception to the placement class itself. Separate promo,
// access and visibility markers still apply, including on descendants.
pub(super) fn is_editorial(body: ElementRef<'_>, token: &str) -> bool {
    if matches!(token, "ad_pc_article_body" | "--ad-article")
        && named(body, "article-body")
        && body
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.value().name() == "article" || named(p, "article-wrap"))
    {
        return true;
    }
    let Some(placement) = token.strip_prefix("ad_") else {
        return false;
    };
    let Some((device, slot)) = placement.split_once('_') else {
        return false;
    };
    matches!(device, "sp" | "pc" | "mobile" | "desktop")
        && matches!(slot, "article_body" | "article_body_tcd")
        && named(body, token)
        && named(body, "article-body")
        && body.child_elements().any(|e| e.value().name() == "p")
        && body
            .prev_siblings()
            .find_map(ElementRef::wrap)
            .is_some_and(|header| {
                (header.value().name() == "header" || named(header, "article-header"))
                    && header.child_elements().any(|e| e.value().name() == "h1")
            })
}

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
