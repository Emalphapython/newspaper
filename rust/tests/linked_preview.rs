use emalpha_newspaper::parse_with_url;

#[test]
fn multiline_preview_link_requires_same_article_and_matching_description() {
    let url = "https://example.org/world/report";
    let lead = "The ministry has agreed to publish a full report on the cost of the proposal.";
    let detail = "The final results will be available before the end of the year.";
    let page = format!(
        r#"<meta property="og:description" content="{lead}…"><main><article><h1>New ministry report</h1><div class="article-body"><div class="m-teaser-main"><a class="c-teaser-lead" href="/world/report?page=1"><p>{lead}<br>{detail}<br>Officials confirmed the news on Friday.</p></a></div></div></article></main>"#
    );
    assert!(parse_with_url(&page, url, "en").text.contains(detail));
    for changed in [
        page.replace("/world/report", "/world/other"),
        page.replace("?page=1", "?page=5"),
        page.replace("<article>", "<article hidden>"),
        page.replacen(lead, "Other news", 1),
    ] {
        assert!(!parse_with_url(&changed, url, "en").text.contains(detail));
    }
}
