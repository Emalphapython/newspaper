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
        for bad in [
            page.replace("main>", "section>"),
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
