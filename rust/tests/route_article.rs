use emalpha_newspaper::parse_with_url;
const URL: &str = "https://example.org/news/24";
const PAGE: &str = r#"<meta property="og:url" content="https://example.org/news/24"><meta property="og:type" content="article"><meta property="og:title" content="Budget agreed"><meta property="og:description" content="The council agreed to provide new funding for the...">
<div data-page='{"component":"details","url":"/news/24","props":{"article":{"id":24,"title":"Budget agreed","status":"published","content":"<p>The council agreed to provide new funding for the town centre.</p><p>The new public library will receive two million euros this year.</p>"},"related":[{"content":"This recommendation is not part of the report."}]}}'></div>"#;
#[test]
fn published_article_on_numeric_route() {
    let t = parse_with_url(PAGE, URL, "en").text;
    assert!(
        t.contains("two million euros") && !t.contains("recommendation"),
        "{t}"
    );
}
#[test]
fn numeric_route_rejects_ambiguous_or_restricted_records() {
    for page in [
        PAGE.replace("published", "draft"),
        PAGE.replace("data-page", "hidden data-page"),
        PAGE.replace("\"id\":24", "\"id\":25"),
        PAGE.replace("\"title\":", "\"isPremium\":true,\"title\":"),
        PAGE.replace("\"title\":", "\"titleIgnored\":"),
        PAGE.replace("org/news/24", "org/news/25"),
        PAGE.replace("funding for the...", "funding for another issue..."),
        PAGE.replace("\"article\":", "\"post\":{},\"article\":"),
        PAGE.replacen("Budget agreed", "Budget delayed", 1),
    ] {
        assert!(parse_with_url(&page, URL, "en").text.is_empty(), "{page}");
    }
}

#[test]
fn conflicting_routes_and_access_flags_prevent_fallback() {
    for flag in ["is_premium", "requires_subscription", "isSubscriberOnly"] {
        let page = PAGE.replace("\"id\":24", &format!("\"id\":24,\"{flag}\":true"));
        assert!(parse_with_url(&page, URL, "en").text.is_empty(), "{flag}");
    }
    for tag in [
        "<link rel=canonical href='https://example.org/news/25'>",
        "<meta property='og:url' content='https://example.org/news/25'>",
    ] {
        assert!(parse_with_url(&format!("{PAGE}{tag}"), URL, "en")
            .text
            .is_empty());
    }
}

#[test]
fn published_slug_uses_only_the_sanitized_body() {
    let url = "https://example.org/archive/article/river-study";
    let page = r#"<meta property="og:url" content="https://example.org/archive/article/river-study">
    <meta property="og:type" content="article"><meta property="og:title" content="River study — Daily">
    <div data-page='{"component":"Article/Show","url":"/archive/article/river-study","props":{"article":{
    "slug":"river-study","title":"Scientists publish river study","meta_title":"River study","status":"published",
    "body_format":"html","body":"<p>Unedited draft material must never reach the reader.</p>",
    "safe_body":"<p>Scientists have published the results of a five year study into river pollution.</p><p>The team collected water samples from seven towns along the river.</p>"}}}'></div>"#;
    let a = parse_with_url(page, url, "en");
    assert!(a.text.contains("seven towns") && !a.text.contains("Unedited"));
    for bad in [
        page.replace("published", "draft"),
        page.replace("safe_body", "raw_body"),
        page.replace("River study — Daily", "Another story"),
        page.replace("\"slug\":\"river-study\"", "\"slug\":\"other\""),
        page.replace("\"article\":{", "\"article\":{\"is_paid\":true,"),
        page.replace(
            "\"article\":{",
            "\"article\":{\"deleted_at\":\"2026-01-01\",",
        ),
        page.replace("data-page", "hidden data-page"),
    ] {
        assert!(parse_with_url(&bad, url, "en").text.is_empty());
    }
}
