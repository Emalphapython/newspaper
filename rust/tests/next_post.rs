use emalpha_newspaper::parse_with_url;
const URL: &str = "https://example.org/trade";
const PAGE: &str = r#"<meta property="og:url" content="https://example.org/trade/">
<meta property="og:type" content="article"><meta property="og:title" content="Trade rises again">
<meta property="og:description" content="The annual trade figures show a large rise in the volume of exports.">
<h1>Trade rises again</h1>
<script id="__NEXT_DATA__" type="application/json">
{"page":"/[slug]","isFallback":false,"query":{"slug":"trade"},"props":{"pageProps":{"post":{"__typename":"Post","status":"publish","title":"Trade rises again","slug":"trade","content":"<p>The annual trade figures show a large rise in the volume of exports.</p><p>Analysts attributed the growth in exports to strong demand in South America.</p>"},"relatedPost":[{"content":"A completely different story."}]}}}
</script>"#;
#[test]
fn published_post_matches_page() {
    let text = parse_with_url(PAGE, URL, "en").text;
    assert!(text.contains("strong demand in South America."), "{text}");
    assert!(!text.contains("different story"));
}
#[test]
fn reject_ambiguous_or_restricted_post() {
    for page in [
        PAGE.replace("publish", "draft"),
        PAGE.replace("<h1>", "<h1 hidden>"),
        PAGE.replace("<h1>", "<h1>Different article</h1><h1>"),
        PAGE.replace("\"post\":", "\"isPremium\":true,\"post\":"),
        PAGE.replace("\"title\":", "\"isAccessibleForFree\":false,\"title\":"),
        PAGE.replacen("Trade rises", "Trade drops", 1),
        PAGE.replacen("annual trade", "monthly trade", 1),
        PAGE.replacen("\"trade\"", "\"other\"", 1),
        PAGE.replace("org/trade/", "org/different/"),
        format!("{PAGE}{PAGE}"),
        format!("<meta name='access' content='paid'>{PAGE}"),
    ] {
        assert!(parse_with_url(&page, URL, "en").text.is_empty(), "{page}")
    }
}
#[test]
fn remove_only_linked_cross_story_prompts() {
    let page=PAGE.replace("<p>Analysts", "<p><strong>BACA JUGA: <a href='/other'>Markets rallied again this year</a></strong></p><p>BACA JUGA: no hyperlink in this quote.</p><p>According to <a href='/source'>the bank</a>, sales doubled.</p><p>Analysts");
    let text = parse_with_url(&page, URL, "en").text;
    assert!(!text.contains("Markets rallied"), "{text}");
    assert!(
        text.contains("no hyperlink in this quote.")
            && text.contains("sales doubled.")
            && text.contains("South America."),
        "{text}"
    );
}
