use emalpha_newspaper::parse;
const TITLE: &str = "The research institute reports steady growth";
const INTRO: &str = "Steady growth of 51.7% in the local businesses";
const NEXT: &str = "Exports increased by more than 25 percent in the past three months.";
#[test]
fn section_summary_confirms_the_report() {
    let html=format!("<title>{TITLE}</title><meta property='og:title' content='{TITLE}'><meta property='og:description' content='{INTRO}More than forecastPhoto'><h1>{TITLE}</h1><div class='articleView' itemprop='articleBody'><p><section class='subview_title'>{INTRO}<br>More than forecast</section></p><div><div class='img_box_desc'>Photo</div></div><p>{NEXT}</p><p>{NEXT}</p><p>{NEXT}</p></div><div>{}</div>","<p>The new recommendation list is available today for the most popular regional brands.</p>".repeat(20));
    let body = parse(&html, "en").text;
    assert!(
        body.contains(INTRO) && body.contains(NEXT) && !body.contains("recommendation"),
        "{body}"
    );
    assert!(!parse(&html.replace("<section ", "<section hidden "), "en")
        .text
        .contains(INTRO));
}
#[test]
fn article_topic_is_not_a_subscription_form() {
    let html=format!("<title>{TITLE}</title><meta property='og:title' content='{TITLE}'><meta property='og:description' content='{TITLE}: Annual report for fiscal year 2026'><p>The company provides news about regional markets.</p><div class='type-post status-publish hentry tag-july-newsletter-edition'><h1>{TITLE}: Annual report</h1><div class='span8'><div class='entry-content'><h2 class='wp-block-heading'>Regional growth</h2><p class='wp-block-paragraph'>{INTRO}</p><p class='wp-block-paragraph'>{NEXT}</p><p class='wp-block-paragraph'>{NEXT}</p></div></div></div>");
    assert!(parse(&html, "en").text.contains(INTRO));
    let label = html.replace("type-post", "type-post ad");
    assert_eq!(parse(&label, "en").text, parse(&html, "en").text);
    let slot = label.replace(
        "<div class='type-post",
        "<div data-ad-slot='placement' class='type-post",
    );
    assert!(!parse(&slot, "en").text.contains(INTRO));
    for token in ["newsletter", "share", "related", "promo"] {
        let widget = html.replace("type-post", &format!("type-post {token}"));
        assert!(!parse(&widget, "en").text.contains(INTRO), "{token}");
    }
    assert!(!parse(&html.replace("type-post ", ""), "en")
        .text
        .contains(INTRO));
    assert!(!parse(
        &html.replace("class='entry-content'", "hidden class='entry-content'"),
        "en"
    )
    .text
    .contains(INTRO));
}
