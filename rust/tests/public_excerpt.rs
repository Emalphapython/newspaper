use emalpha_newspaper::parse;
#[test]
fn restricted_selector_does_not_cover_adjacent_public_preview() {
    let lead = "The bank will begin taking applications at eleven on Monday morning.";
    let html = format!(
        r#"<script type="application/ld+json">{{"@graph":[{{"@type":"NewsArticle","isAccessibleForFree":false,"hasPart":[{{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".paywall"}}]}}]}}</script><article><section class="fade-text"><p>{lead}</p></section><section class="paywall"><div class="notify-box"><p>Sign up for the subscription to read the rest of the story.</p></div></section></article>"#
    );
    assert_eq!(parse(&html, "en").text, lead);
    for blocked in [
        html.replace(".paywall", ".fade-text"),
        html.replace("class=\"fade-text\"", "hidden class=\"fade-text\""),
        html.replace("class=\"fade-text\"", "class=\"fade-text paywall\""),
        html.replace("application/ld+json", "text/plain"),
    ] {
        assert!(parse(&blocked, "en").text.is_empty());
    }
}
