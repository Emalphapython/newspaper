use emalpha_newspaper::parse;
const TEXT: &str = "The town council has approved a plan to restore the old town hall this year.";
const END: &str = "Construction will begin on the first day of spring and finish by September.";
#[test]
fn no_inline_ads_describes_a_layout_without_ads() {
    let h = format!("<div class='story--no-inline-ads'><p>{TEXT}</p></div>");
    assert_eq!(parse(&h, "en").text, TEXT);
    for label in ["story--no-inline-ads ads", "story--inline-ads"] {
        let labeled = h.replace("story--no-inline-ads", label);
        assert_eq!(parse(&labeled, "en").text, TEXT);
        assert!(parse(
            &labeled.replace("<div ", "<div data-ad-slot='footer' "),
            "en"
        )
        .text
        .is_empty());
    }
    for class in ["promo--no-inline-ads", "related--inline-ads"] {
        assert!(parse(&h.replace("story--no-inline-ads", class), "en")
            .text
            .is_empty());
    }
}
#[test]
fn main_grid_has_structured_news_article() {
    let h = format!(
        r#"<main><div class="story-grid story-grid_page story-grid_page_menu"><div itemscope itemtype="https://schema.org/NewsArticle"><div itemprop="headline">New plan for town hall</div><div itemprop="articleBody">{TEXT}</div></div></div></main>"#
    );
    assert_eq!(parse(&h, "en").text, TEXT);
    for bad in [
        h.replace("main", "nav"),
        h.replace("NewsArticle", "ItemList"),
        h.replace("articleBody", "credit"),
        h.replace("headline", "label"),
        h.replace("story-grid_page_menu", "menu"),
        h.replace("itemscope", "hidden itemscope"),
    ] {
        assert!(parse(&bad, "en").text.is_empty());
    }
}
#[test]
fn current_post_with_a_separate_sidebar() {
    let h = format!(
        r#"<body class="single-post postid-123"><div><div class="sidebar"><h1>New plan for town hall</h1><article id="post-123" class="status-publish"><p>{TEXT}</p></article></div><aside></aside></div></body>"#
    );
    assert_eq!(parse(&h, "en").text, TEXT);
    for bad in [
        h.replace("post-123", "post-456"),
        h.replace("single-post", "archive"),
        h.replace("aside", "div"),
        h.replace("status-publish", "status-private"),
        h.replace("sidebar", "sidebar related"),
        h.replace("<article", "<article hidden"),
    ] {
        assert!(parse(&bad, "en").text.is_empty());
    }
}
#[test]
fn completed_website_stream_needs_matching_free_article() {
    let h = format!(
        r#"<meta property="og:type" content="website"><body><!--$?--><template id="B:1"></template>
 <div hidden id="S:1"><script type="application/ld+json">{{"@type":"NewsArticle","headline":"New plan for town hall","isAccessibleForFree":true}}</script>
 <h1>New plan for town hall</h1><p>{TEXT}</p><p>{END}</p></div><script>$RC("B:1","S:1")</script>"#
    );
    assert_eq!(parse(&h, "en").text, format!("{TEXT}\n\n{END}"));
    for bad in [
        h.replace("true", "false"),
        h.replace("<h1>New", "<h1>Other"),
        h.replace("NewsArticle", "ItemList"),
        h.replace("<h1>", "<h1 hidden>"),
        h.replace("B:1\",", "B:9\","),
        h.replace("<p>", "<p hidden>"),
    ] {
        assert!(parse(&bad, "en").text.is_empty());
    }
}
