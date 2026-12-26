use emalpha_newspaper::parse_with_url;

const URL: &str = "https://example.org/news";
const PAGE: &str = r#"<title>Rising costs in the economy</title><meta property="og:type" content="article"><meta property="og:description" content="The cost of imports is rising faster than forecast.">
<script type="application/ld+json">{"@type":"NewsArticle","url":"https://example.org/news","headline":"Rising costs in the economy","isAccessibleForFree":true}</script>
<main><h1>Rising costs in the economy</h1><!--$?--><template id="B:1"></template><!--/$--></main>
<div hidden id="S:1"><div id="ob-article-body"><span>The cost of imports is rising faster than forecast.</span><div class="contents">
<div class="abc_body-text"><p>The central bank expects the cost of fuel to rise by another ten percent.</p></div>
<div class="border-premium"><a href="/other">Other premium story</a></div>
<div class="abc_body-text"><p>The government will publish the next figures in February.</p></div></div></div></div><script>$RC("B:1","S:1")</script>"#;
#[test]
fn unrelated_premium_card_inside_public_stream() {
    let article = parse_with_url(PAGE, URL, "en");
    assert!(
        article.text.contains("cost of fuel")
            && article.text.contains("February")
            && !article.text.contains("premium story"),
        "{}",
        article.text
    );
}
#[test]
fn require_public_identity_visible_content_and_completed_main() {
    for bad in [
        PAGE.replace("true", "false"),
        PAGE.replace("https://example.org/news", "https://example.org/other"),
        PAGE.replace("$RC", "$RX"),
        PAGE.replace("<main>", "<main hidden>"),
        PAGE.replace("abc_body-text", "abc_body-text paywall"),
        PAGE.replace("<p>", "<p hidden>"),
        PAGE.replace("<span>The cost", "<span>A cost"),
        PAGE.replace("<main>", "<aside>"),
        PAGE.replace("<main>", "<script>{\"isPremium\":true}</script><main>"),
    ] {
        assert!(!parse_with_url(&bad, URL, "en")
            .text
            .contains("cost of fuel"));
    }
}

#[test]
fn premium_recommendation_must_target_another_story() {
    let page = PAGE.replace("<main>", r#"<script>self.__next_f.push([1,"{\"title\":\"Other\",\"url\":\"/other\",\"isPremium\":true}"])</script><main>"#);
    assert!(parse_with_url(&page, URL, "en").text.contains("February"));
    assert!(!parse_with_url(&page.replace("/other", "/news"), URL, "en")
        .text
        .contains("February"));
    for alias in [
        "/news?edition=mobile",
        "/news#top",
        "/news/",
        "//example.org/news",
    ] {
        assert!(
            !parse_with_url(&page.replace("/other", alias), URL, "en")
                .text
                .contains("February"),
            "{alias}"
        );
    }
}

#[test]
fn keep_visible_photo_fact_with_completed_story() {
    let caption = "The price of the commodity has fallen from 35 to 21 dollars per pound in just three months.";
    let page = PAGE.replace(
        "</h1>",
        &format!("</h1><div><img alt='{caption}'></div><div><p>{caption}</p></div>"),
    );
    let text = parse_with_url(&page, URL, "en").text;
    assert_eq!(text.matches(caption).count(), 1, "{text}");
    assert!(text.contains("cost of fuel"));
    let hidden = page.replace("<p>The price", "<p hidden>The price");
    assert!(!parse_with_url(&hidden, URL, "en").text.contains(caption));
}

#[test]
fn public_panels_respect_other_access_declarations() {
    for flag in [
        r#"<meta name="premium" content="true">"#,
        r#"<script>{"isPremium":"members"}</script>"#,
        r#"<script>{"isPremium":"registration"}</script>"#,
        r#"<script>{"isPremium":          true}</script>"#,
    ] {
        let page = PAGE.replace("<main>", &format!("{flag}<main>"));
        assert!(
            !parse_with_url(&page, URL, "en")
                .text
                .contains("cost of fuel"),
            "{flag}"
        );
    }
    let page = PAGE.replace(
        "class=\"abc_body-text\"",
        "class=\"abc_body-text\" data-level='premium'",
    );
    assert!(!parse_with_url(&page, URL, "en")
        .text
        .contains("cost of fuel"));
}
