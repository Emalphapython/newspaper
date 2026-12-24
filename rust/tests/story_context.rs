use emalpha_newspaper::parse;
const FACT:&str="The new agreement was reached on Wednesday after three years of negotiations between officials from both countries.";
#[test]
fn inert_article_form_keeps_only_news() {
    let h=format!("<form name='_newscontent_fromname'><div class='art-body'><div class=v_news_content><p>{FACT}</p><p>{FACT}</p></div></div></form>");
    assert!(parse(&h, "en").text.contains(FACT));
}
#[test]
fn long_disclaimer_does_not_outscore_body_copy() {
    let legal =
        "By using this service you agree to the terms and conditions of this site and its owners.";
    let h = format!(
        "<div class=bodycopy><p>{FACT}</p></div><div class='disclaimer parbase'>{}</div>",
        format!("<p>{legal}</p>").repeat(10)
    );
    assert_eq!(parse(&h, "en").text, FACT);
}
#[test]
fn caption_only_page_with_corroborated_free_story() {
    let h = format!(
        r#"<h1>Talks reach a new stage</h1><figcaption>The representative arrived for the meeting at the airport on Friday.</figcaption><script type="application/ld+json">{{"@type":"NewsArticle","headline":"Talks reach a new stage","articleBody":"{FACT} {FACT} {FACT}","isAccessibleForFree":true}}</script>"#
    );
    assert!(parse(&h, "en").text.contains(FACT));
    let layout = h
        .replace("<h1>", "<h1 class=b-headline>")
        .replace("NewsArticle", "ReportageNewsArticle");
    assert!(parse(&format!("{layout}<h1>Related news</h1>"), "en")
        .text
        .contains(FACT));
    assert!(!parse(
        &format!("{layout}<h1 class=b-headline>Other article</h1>"),
        "en"
    )
    .text
    .contains(FACT));
    assert!(!parse(&h.replace(":true", ":false"), "en")
        .text
        .contains(FACT));
}
#[test]
fn published_route_payload_is_bound_to_its_url() {
    use emalpha_newspaper::parse_with_url;
    let h = format!(
        r#"<title>Regional website</title><div data-page='{{"component":"Frontend/News/Show","url":"/election-results","props":{{"post":{{"slug":"election-results","status":"published","title":"The election results","content":"<p>{FACT}</p><p>{FACT}</p>"}}}}}}'></div>"#
    );
    let url = "https://example.org/election-results";
    let a = parse_with_url(&h, url, "en");
    assert_eq!(a.title, "The election results");
    assert!(a.text.contains(FACT));
    let restricted = h.replace(r#""props":{"#, r#""props":{"isPaywalled":true,"#);
    assert!(parse_with_url(&restricted, url, "en").text.is_empty());
    for field in [
        r#""url":"https://example.org/other""#,
        r#""sponsored":true"#,
        r#""requiresSubscription":true"#,
        r#""isPaywalled":true"#,
        r#""locked":1"#,
    ] {
        let bad = h.replace(r#""status""#, &format!(r#"{field},"status""#));
        assert!(parse_with_url(&bad, url, "en").text.is_empty(), "{field}");
    }
    assert!(parse_with_url(&h, "https://example.org/other", "en")
        .text
        .is_empty());
    assert!(parse_with_url(&h.replace("published", "draft"), url, "en")
        .text
        .is_empty());
    assert!(parse_with_url(
        &h.replace(r#""status""#, r#""isLocked":true,"status""#),
        url,
        "en"
    )
    .text
    .is_empty());
}

#[test]
fn a_related_story_after_the_footer_cannot_replace_a_photo_report() {
    let other="The town council met with representatives of the local housing authority to discuss a development plan.";
    let html=format!("<title>Financial reform</title><article><header><h1>Financial reform</h1></header><section itemprop=articleBody><div><img src='picture.jpg'><p>{FACT}</p></div></section><footer>End</footer><div><article><h2>More reports</h2>{}</article></div></article>",format!("<p>{other}</p>").repeat(8));
    assert_eq!(parse(&html, "en").text, FACT);
    assert!(!parse(&html.replace("<section ", "<section hidden "), "en")
        .text
        .contains(FACT));
}
