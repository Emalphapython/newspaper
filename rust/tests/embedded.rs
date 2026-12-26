use emalpha_newspaper::parse;

const DATA: &str = r#"<script>
preinit.articleData = {"status":"ok","post":{"type":"post","status":"publish","content":"<p>The mayor spoke to the press at the end of the day.</p>"}};
</script>"#;
#[test]
fn only_published_json_when_empty() {
    assert_eq!(
        parse(DATA, "en").text,
        "The mayor spoke to the press at the end of the day."
    );
    let story = "The main story opens with the latest news from the city.";
    assert_eq!(
        parse(&format!("{DATA}<article><p>{story}</p></article>"), "en").text,
        story
    );
    for bad in [
        DATA.replace("publish", "draft"),
        DATA.replace("ok", "error"),
        DATA.replace("}};", "}} + call();"),
        DATA.replace("}};", ";"),
        DATA.replace("mayor", &"x".repeat(262144)),
    ] {
        assert_eq!(parse(&bad, "en").text, "");
    }
}

#[test]
fn access_and_inertness_apply_to_post_assignments() {
    for page in [
        format!("<template>{DATA}</template>"),
        format!("<div class=paywall></div>{DATA}"),
        format!(r#"<script>{{"isAccessibleForFree":false}}</script>{DATA}"#),
        format!(r#"<script>{{"isLocked":true}}</script>{DATA}"#),
    ] {
        assert!(parse(&page, "en").text.is_empty());
    }
}

#[test]
fn only_matching_published_article_can_replace_its_event() {
    let url = "https://example.org/articles/funding";
    let page = r#"<title>Funding approved | Local</title><meta property="og:url" content="https://example.org/articles/funding"><meta property="og:title" content="Funding approved | Local"><meta property="og:description" content="The city council voted to approve a grant of $4 million."><p>Join the annual conference where the leading suppliers will present their plans for the next decade.</p><script id="__NEXT_DATA__" type="application/json">{"page":"/articles/[slug]","query":{"slug":"funding"},"isFallback":false,"props":{"pageProps":{"article":{"slug":"funding","publishedAt":"2026-10-01","title":"Funding approved","summary":"The city council voted to approve a grant of $4 million.","body":"<p>The city council voted to approve a grant of $4 million.</p><p>The board retained 58% of the shares in the company.</p>","relatedEvents":[{"description":"Join the annual conference where the leading suppliers will present their plans for the next decade."}]}}}}</script>"#;
    let extract = |s: &str| emalpha_newspaper::parse_with_url(s, url, "en").text;
    assert_eq!(extract(page),"The city council voted to approve a grant of $4 million.\n\nThe board retained 58% of the shares in the company.");
    for bad in [
        page.replace(r#""isFallback":"#, r#""isPreview":true,"isFallback":"#),
        page.replace(r#""publishedAt":"#, r#""isPublished":false,"publishedAt":"#),
        page.replace(r#""publishedAt":"#, r#""isDraft":true,"publishedAt":"#),
        page.replace(r#""publishedAt":"#, r#""isPrivate":true,"publishedAt":"#),
        page.replace(r#""publishedAt":"#, r#""paywall":true,"publishedAt":"#),
        page.replace(r#""publishedAt":"#, r#""access":"paid","publishedAt":"#),
        page.replacen(
            "Join the annual conference",
            "The governor held a summit",
            1,
        ),
        page.replacen(r#""slug":"funding""#, r#""slug":"other""#, 1),
        page.replace(r#""publishedAt":"#, r#""isPremium":true,"publishedAt":"#),
        page.replace(r#""publishedAt":"#, r#""status":"draft","publishedAt":"#),
        page.replace("<p>The board", "<p class='paywall'>The board"),
        page.replace("decade.</p>", "decade. New reporting here.</p>"),
    ] {
        assert!(!extract(&bad).contains("58%"));
    }
}
