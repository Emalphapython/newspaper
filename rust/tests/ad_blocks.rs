use emalpha_newspaper::parse;

const FIRST: &str =
    "The city council voted to approve the final budget on Tuesday after several months of debate.";
const LAST:&str="Members of the council will return to the city next week to discuss their plans for the coming year.";
const CAPTION: &str =
    "Watch the game with your favorite team and follow the latest updates on the regional results.";

fn body(middle: &str) -> String {
    parse(
        &format!("<article><p>{FIRST}</p>{middle}<p>{LAST}</p></article>"),
        "en",
    )
    .text
}

#[test]
fn removes_repeated_ad_controls_but_preserves_reporting() {
    let label="<p class='Disclosure_disclosure__123'>Advertisement<span><span>|</span><a class='Disclosure_removeAdsLink__456' href='/subscriptions'>Remove ads.</a></span></p>";
    assert_eq!(
        body(&format!("{label}{label}")),
        format!("{FIRST}\n\n{LAST}")
    );
    let reporting = label.replace(
        "Advertisement",
        "Advertisement revenue was up by thirty percent at the end of the quarter.",
    );
    assert!(body(&reporting)
        .contains("Advertisement revenue was up by thirty percent at the end of the quarter."));
}

#[test]
fn only_the_titled_video_card_is_excluded() {
    let video=format!("<div class='link-list__video'><div data-playerid='abc'><img src='thumb.jpg'></div><figcaption class='s-multimedia__caption'>{CAPTION}</figcaption></div>");
    let card = format!(
        "<div class='link-list'><div class='link-list__title'>Suggested clips</div>{video}</div>"
    );
    assert_eq!(body(&card), format!("{FIRST}\n\n{LAST}"));
    assert_eq!(body(&video), format!("{FIRST}\n\n{CAPTION}\n\n{LAST}"));
}

#[test]
fn tracked_ad_placement_does_not_contribute_its_heading_or_prose() {
    let headline = "A new report on city finances";
    let pitch="Our exclusive guide will show you how to make the most of the latest changes to the city budget.";
    let card = format!(
        r#"<div class="g g-10"><div class="g-single a-42"><h2>{headline}</h2><p>{pitch}</p><div><a data-track="campaign" class="btn btn-cta" href="/report" rel="nofollow">Open the guide</a></div></div></div>"#
    );
    assert_eq!(body(&card), format!("{FIRST}\n\n{LAST}"));
    for editorial in [
        card.replace("g-single a-42", "story-section"),
        card.replace("data-track", "data-id"),
    ] {
        assert_eq!(
            body(&editorial),
            format!("{FIRST}\n\n{headline}\n\n{pitch}\n\n{LAST}")
        );
    }
}

#[test]
fn nested_ad_must_not_erase_the_surrounding_story() {
    let ad = r#"<aside class="ad"><a href="/promo" class="btn-cta" rel="nofollow" data-track="click">Read more</a></aside>"#;
    for wrapper in ["g-single", "g-single a-42"] {
        let html = format!(
            "<main><div class='g'><div class='{wrapper}'><article><p>{FIRST}</p><p>{LAST}</p></article>{ad}</div></div></main>"
        );
        assert_eq!(parse(&html, "en").text, format!("{FIRST}\n\n{LAST}"));
    }
}
