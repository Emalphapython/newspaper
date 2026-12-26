use emalpha_newspaper::parse;

#[test]
fn available_widgets_are_not_the_article_itself() {
    let lead = "The price of copper has risen again this year as factories increase their demand for metal.";
    let end =
        "The new shipments from mines overseas will take another six months to reach the market.";
    let page = format!("<article><div id='content' class='widget-content-parsed flw-article-text-content flw-article-image-caption flw-article-author-byline flw-widget-newsletter'><div id='article-body'><p>{lead}</p><div class='newsletter'><p>Subscribe to our newsletter today and receive all the news from around the world.</p></div><p>{end}</p></div></div></article>");
    assert_eq!(parse(&page, "en").text, format!("{lead}\n\n{end}"));
    for marker in ["promo", "newsletter", "byline"] {
        assert!(parse(
            &page.replace("class='widget", &format!("class='{marker} widget")),
            "en"
        )
        .text
        .is_empty());
    }
}
