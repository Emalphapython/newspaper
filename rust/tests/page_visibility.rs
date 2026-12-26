use emalpha_newspaper::parse;

const INTRO: &str =
    "The finance ministry is preparing to publish the new employment figures this Friday.";
#[test]
fn page_loading_style_does_not_hide_the_whole_document() {
    let page = format!("<body style='visibility:hidden'><article><p>{INTRO}</p></article></body>");
    assert_eq!(parse(&page, "en").text, INTRO);
    assert!(
        parse(&page.replace("visibility:hidden", "display:none"), "en")
            .text
            .is_empty()
    );
}
#[test]
fn keep_public_intro_instead_of_hidden_continuation_or_copy_dialog() {
    let page=format!("<main><div class='story-contents'><p id='first-element'>{INTRO}</p><div class='paywall' style='display:block;visibility:hidden'><p>The hidden unemployment rate is now over 5 percent.</p></div></div><div class='copy-blocker'><div class='copy-blocker__modal'><p>Please share this link rather than copying the story from our website. For information and access, contact our newsroom during business hours.</p></div></div></main>");
    assert_eq!(parse(&page, "en").text, INTRO);
}
#[test]
fn whole_layout_mask_is_distinct_from_a_hidden_story_section() {
    for page in [
        format!("<table><tr><td class='layout-content'><div id='content' class='content' style='visibility:hidden'><div class='article-top'>Report</div><div class='article-content'><p>{INTRO}</p></div><div class='article-comments'></div></div></td></tr></table>"),
        format!("<main><div class='themify_builder_content tb_generate_css' style='visibility:hidden;opacity:0'><div class='module_row'><h1>Employment figures</h1></div><div class='module_row'><p>{INTRO}</p></div></div></main>"),
    ] {
        assert_eq!(parse(&page,"en").text, INTRO);
        for hidden in [page.replace("visibility:hidden", "display:none"), page.replace("style=", "hidden style="),page.replace("style=", "aria-hidden='true' style="),page.replace("style=", "data-access='premium' style=")] {
            assert!(parse(&hidden,"en").text.is_empty());
        }
    }
}
#[test]
fn recommendation_card_in_a_subscription_offer_is_not_the_report() {
    let other="The central bank has released new figures on payments to households and how many families will benefit from the proposed change in the law.";
    let page=format!("<title>Housing and regional development</title><article><div class='wall paywall'><section><article><p class='p2-teaser'>{other}</p></article></section></div></article>");
    assert!(parse(&page, "en").text.is_empty());
    let preview = page.replace("<div class=", &format!("<p>{INTRO}</p><div class="));
    assert_eq!(parse(&preview, "en").text, INTRO);
    assert_eq!(
        parse(&page.replace("wall paywall", "editorial"), "en").text,
        other
    );
}
#[test]
fn duplicate_subscription_prices_must_not_stop_empty_body_retry() {
    let price = "Get our full reporting on the city's finances for only $2.99 for the first year.";
    let page = format!("<title>Regional economy</title><article><div class='wall paywall'><h3 class='paywall__label desktop'>{price}</h3><h3 class='paywall__label mobile'>{price}</h3></div></article>");
    let text = parse(&page, "en").text;
    assert!(text.is_empty(), "{text}");
}

#[test]
fn project_panels_between_story_and_comments() {
    let html=format!("<table><tr><td class='layout-content'><div id='content' style='visibility:hidden'><div class='article-top'>Report</div><div class='article-content'><p>{INTRO}</p></div><div class='article-projects'></div><div class='section-header'></div><div class='articles'></div><div class='article-comments'></div></div></td></tr></table>");
    assert_eq!(parse(&html, "en").text, INTRO);
    assert!(
        parse(&html.replace("visibility:hidden", "display:none"), "en")
            .text
            .is_empty()
    );
}
