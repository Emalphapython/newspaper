//! Exclude standalone ad controls and recommendation cards before scoring.
//! Do not remove a matching string elsewhere in the article.
use super::named;
use scraper::ElementRef;

// A page may configure its ad server on the reading column itself. Only
// treat a declared slot as a separate pitch when the publisher also marks
// it as complementary and links to sponsored content inside it.
pub(super) fn sponsored_slot(e: ElementRef) -> bool {
    if !matches!(e.value().name(), "div" | "section" | "aside")
        || !e
            .attr("role")
            .is_some_and(|r| r.trim().eq_ignore_ascii_case("complementary"))
        || super::article_body(e)
    {
        return false;
    }
    let mut sponsored = false;
    for n in e.descendent_elements() {
        if matches!(n.value().name(), "main" | "article" | "h1") || super::article_body(n) {
            return false;
        }
        sponsored |= n.value().name() == "a"
            && n.attr("rel").is_some_and(|v| {
                v.split_ascii_whitespace()
                    .any(|t| t.eq_ignore_ascii_case("sponsored"))
            });
    }
    sponsored
}

pub(super) fn supplement(e: ElementRef, class: Option<&str>) -> bool {
    let Some(class) = class else { return false };
    match e.value().name() {
        // An app promotion can outscore the actual video description. Exclude
        // its compact logo and pitch, even if the container has no ad label.
        "div" if class.contains("banner-info") && named(e, "banner-info") => {
            let mut parts = e.child_elements();
            matches!((parts.next(), parts.next(), parts.next()),
                (Some(logo), Some(pitch), None)
                if named(logo, "banner-logo") && named(pitch, "banner-description")
                && logo.child_elements().any(|n| n.value().name() == "img")
                && pitch.child_elements().all(|n| n.value().name() == "span")
                && super::next_element(e).is_some_and(|link|
                    link.value().name() == "a" && link.attr("href").is_some()
                    && (link.attr("download").is_some() || named(link, "button"))))
        }
        // A single ad placement can look like a complete story section.
        // Require a tracked call to action inside the placement so an
        // editorial link or an ordinary heading cannot hide nearby prose.
        "div" if class.contains("g-single") && named(e, "g-single") => {
            // A layout wrapper can also contain an entire article and an
            // independent nested ad. Only discard a standalone placement.
            if !e
                .parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|parent| named(parent, "g"))
                || !class.split_ascii_whitespace().any(|token| {
                    token
                        .strip_prefix("a-")
                        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
                })
                || e.descendent_elements().any(|child| {
                    matches!(child.value().name(), "article" | "main" | "aside")
                        || (child != e && named(child, "g-single"))
                        || child
                            .attr("itemprop")
                            .is_some_and(|v| v.split_ascii_whitespace().any(|t| t == "articleBody"))
                })
            {
                return false;
            }
            e.descendent_elements().any(|a| {
                a.value().name() == "a"
                    && named(a, "btn-cta")
                    && a.attr("data-track").is_some_and(|id| !id.trim().is_empty())
                    && a.attr("href").is_some()
                    && a.attr("rel").is_some_and(|rel| {
                        rel.split_ascii_whitespace().any(|r| {
                            r.eq_ignore_ascii_case("nofollow")
                                || r.eq_ignore_ascii_case("sponsored")
                        })
                    })
            })
        }
        // A subscription callout between rules is independent of the story.
        "p" if class.contains("wp-block-paragraph")
            && e.text()
                .next()
                .is_some_and(|s| s.trim_start().starts_with("Subscribe ")) =>
        {
            e.prev_siblings()
                .find_map(ElementRef::wrap)
                .is_some_and(|n| n.value().name() == "hr")
                && e.next_siblings()
                    .find_map(ElementRef::wrap)
                    .is_some_and(|n| n.value().name() == "hr")
                && e.child_elements().count() == 1
                && e.child_elements().any(|a| {
                    a.value().name() == "a"
                        && a.attr("href")
                            .is_some_and(|v| v.ends_with("/subscriptions/"))
                })
                && e.text().map(str::len).sum::<usize>() < 180
        }
        "p" if class.contains("disclosure") => {
            // The compact label is followed by one control, not a paragraph
            // about advertising or a financial disclosure with an inline link.
            let mut children = e.child_elements();
            let (Some(control), None) = (children.next(), children.next()) else {
                return false;
            };
            control.value().name() == "span"
                && e.text()
                    .next()
                    .is_some_and(|s| s.trim().eq_ignore_ascii_case("advertisement"))
                && control.child_elements().last().is_some_and(|a| {
                    a.value().name() == "a"
                        && a.attr("href").is_some()
                        && a.attr("class").is_some_and(|c| c.contains("removeAdsLink"))
                })
                && control
                    .next_siblings()
                    .all(|n| n.value().as_text().is_none_or(|s| s.trim().is_empty()))
        }
        "div" if class.contains("link-list") && named(e, "link-list") => {
            // A titled list with a video card is a recommendation. Keep
            // ordinary inline videos and their editorial captions.
            let mut children = e.child_elements();
            let (Some(title), Some(video), None) =
                (children.next(), children.next(), children.next())
            else {
                return false;
            };
            named(title, "link-list__title")
                && named(video, "link-list__video")
                && video
                    .child_elements()
                    .any(|n| n.value().name() == "figcaption")
                && !e
                    .descendent_elements()
                    .any(|n| matches!(n.value().name(), "p" | "article" | "blockquote"))
        }
        _ => false,
    }
}
