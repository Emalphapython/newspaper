use emalpha_newspaper::parse;

const FIRST: &str = "The regional council approved a change to the visitor levy after consulting residents on Tuesday.";
const LAST: &str =
    "Hotel operators must now submit their returns before the end of the following calendar month.";
const AD: &str =
    "Subscribe to our weekly newsletter to receive exclusive discounts and travel tips.";

#[test]
fn menu_beside_editorial_column() {
    let page = format!("<main><h1>Visitor levy changes</h1><div class='row row-column-menu-left'><aside><p>{AD}</p></aside><section class='it-page-sections-container'><div><p>{FIRST}</p><p>{LAST}</p></div></section></div></main>");
    assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
    for bad in ["menu", "sidebar", "paywall"] {
        assert!(
            parse(&page.replace("row row-", &format!("{bad} row row-")), "en")
                .text
                .is_empty()
        );
    }
}

#[test]
fn main_inside_page_ad_wrapper() {
    for attr in ["id='ad-cover-content'", "class='ads_parent'"] {
        let page=format!("<div {attr}><div class='ad'><p>{AD}</p></div><div><main><h1>Visitor levy changes</h1><article><p>{FIRST}</p><p>{LAST}</p></article></main></div></div>");
        assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
        let alternate = page.replace("main>", "section>");
        assert_eq!(parse(&alternate, "en").text, format!("{FIRST}\n\n{LAST}"));
        for bad in [
            page.replacen("<div ", "<div data-ad-slot='header' ", 1),
            page.replace("<main>", "<main hidden>"),
            page.replace("<main>", "<main class='paywall'>"),
        ] {
            assert!(parse(&bad, "en").text.is_empty());
        }
    }
}

#[test]
fn separate_appendix_of_more_stories_cannot_replace_main() {
    let extra = (0..7).map(|n| format!("<p>The newly signed agreement will cover an additional {n} towns and cities across the entire country.</p>")).collect::<String>();
    let page=format!("<main><article><h1>Visitor levy changes</h1><p>{FIRST}</p><p>{LAST}</p></article></main><div class='more-posts-wrapper'><article><h2>Trade deal</h2>{extra}</article></div>");
    assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
    assert!(
        parse(&page.replace("more-posts-wrapper", "continuation"), "en")
            .text
            .contains("agreement")
    );
}

#[test]
fn ad_wrapper_cannot_restore_a_restricted_story() {
    let page = format!(
        r#"<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":false}}</script><div id="ad-cover-content"><main><article><h1>Visitor levy changes</h1><p>{FIRST}</p><p>{LAST}</p></article></main></div>"#
    );
    assert!(parse(&page, "en").text.is_empty());
}

#[test]
fn menu_dismissal_wrapper_keeps_the_story_ahead_of_a_confirmation() {
    let story = format!("<div class='close-menu-container'><main><h1>Visitor levy changes</h1><article><p>{FIRST}</p><p>{LAST}</p></article></main></div>");
    let notice = "<div><h4>Thank you</h4><p>Your request has been received and we will respond as soon as the team is available to review the details.</p></div>";
    assert_eq!(
        parse(&format!("{story}{notice}"), "en").text,
        format!("{FIRST}\n\n{LAST}")
    );
    for kind in [
        "class='ad'",
        "class='newsletter'",
        "class='related'",
        "class='comments'",
        "data-ad-slot='side'",
    ] {
        let layout = story.replace("<main>", &format!("<div {kind}><p>{AD}</p></div><main>"));
        assert_eq!(
            parse(&layout, "en").text,
            format!("{FIRST}\n\n{LAST}"),
            "{kind}"
        );
    }
    for bad in [
        story.replace("close-menu-container", "menu"),
        story.replace("close-menu-container", "close-menu-container promo"),
        story.replace("<main>", "<main hidden>"),
        story.replace("<main>", "<main class='paywall'>"),
        story.replace("<article>", "<article data-paid='true'>"),
        story.replace("<main>", "<main inert>"),
        story.replace("<article>", "<article data-premium='true'>"),
        story.replace("<p>", "<p data-restricted='true'>"),
        story.replace("article>", "div>"),
        story.replace("main>", "section>"),
        story.replace("h1>", "h2>"),
        format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":false}}</script>{story}"#
        ),
    ] {
        assert!(parse(&bad, "en").text.is_empty(), "{bad}");
    }
}
