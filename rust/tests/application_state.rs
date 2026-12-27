use emalpha_newspaper::parse_with_url;

const URL: &str = "https://example.org/report";
const BODY: &str = "Exports increased twelve percent in the first quarter as regional demand recovered.\n\nThe agency said exports of medical supplies rose faster than sales of machinery.";
const PAGE: &str = r#"<meta property="og:type" content="article">
<meta property="og:title" content="Quarterly exports rebound">
<meta property="og:url" content="https://example.org/report">
<h1>Quarterly exports rebound</h1>
<script type="application/json" id="__NEXT_DATA__">
{"props":{"pageProps":{"article":{
"headline":"Quarterly exports rebound","url":"https://example.org/report",
"isAccessibleForFree":true,"status":"published",
"articleBody":"Exports increased twelve percent in the first quarter as regional demand recovered.\n\nThe agency said exports of medical supplies rose faster than sales of machinery."
},"related":[{"articleBody":"Unrelated news."}]}}}
</script>"#;

#[test]
fn recover_public_route_without_browser() {
    assert_eq!(parse_with_url(PAGE, URL, "en").text, BODY);
}

#[test]
fn next_state_requires_one_active_bounded_json_script() {
    let extract = |page: &str| parse_with_url(page, URL, "en").text;
    // A second active state is ambiguous even when its MIME type is wrong.
    let extra = r#"<script id="__NEXT_DATA__">{}</script>"#;
    assert!(extract(&format!("{PAGE}{extra}")).is_empty());
    assert_eq!(
        extract(&format!("{PAGE}<template>{extra}</template>")),
        BODY
    );
    assert!(extract(&PAGE.replace("application/json", "text/plain")).is_empty());
    let (_, script) = PAGE.split_once("<script ").unwrap();
    let (_, payload) = script.split_once('>').unwrap();
    let raw = payload.strip_suffix("</script>").unwrap();
    let padding = " ".repeat(1024 * 1024 - raw.len());
    let page = PAGE.replace("</script>", &format!("{padding}</script>"));
    assert_eq!(extract(&page), BODY);
    assert!(extract(&page.replace("</script>", " </script>")).is_empty());
}

#[test]
fn preserve_visible_story() {
    let text =
        "The government corrected the figures this afternoon following a revision by the agency.";
    let page = format!("{PAGE}<article><p>{text}</p></article>");
    assert_eq!(parse_with_url(&page, URL, "en").text, text);
}

#[test]
fn reject_unverified_state() {
    for page in [
        PAGE.replace("published", "draft"),
        PAGE.replace("true", "false"),
        PAGE.replace("\"pageProps\":", "\"preview\":true,\"pageProps\":"),
        PAGE.replace("\"article\":", "\"relatedArticle\":"),
        PAGE.replace("<h1>", "<h1 hidden>"),
        PAGE.replace("<h1>Quarterly", "<h1>Previous"),
        PAGE.replace("\"headline\":\"Quarterly", "\"headline\":\"Previous"),
        PAGE.replace(
            "\"url\":\"https://example.org/report\"",
            "\"url\":\"https://example.org/other\"",
        ),
        PAGE.replace("Exports increased", "<span hidden>Exports increased</span>"),
        PAGE.replace("<script", "<template><script")
            .replace("</script>", "</script></template>"),
        format!("{PAGE}{PAGE}"),
        format!("<div class='paywall'></div>{PAGE}"),
        format!("<link rel='canonical' href='https://example.org/other'>{PAGE}"),
    ] {
        assert!(parse_with_url(&page, URL, "en").text.is_empty(), "{page}");
    }
}

// Reduced forms of cached routes 16205 and 35517, with synthetic reporting.
const WIRE: &str = r#"<meta property="og:url" content="https://wire.example/">
<meta property="og:title" content="Exports rise">
<meta property="og:description" content="Exports rose for the third month in a row as new factories opened. Orders doubled in April and increased further in May.">
<script type="application/json" id="__NEXT_DATA__">
{"page":"/[uuid]","query":{"uuid":"N123"},"isFallback":false,
"props":{"pageProps":{"newsDetails":{"uuid":"N123","published_at":1234567890,
"title":"Exports rise","content":"Exports rose for the third month in a row as new factories opened.\n    Orders doubled in April and increased further in May."}}}}</script>"#;

#[test]
fn public_wire_copy_requires_full_confirmation() {
    let url = "https://www.wire.example/N123";
    let text = parse_with_url(WIRE, url, "").text;
    assert_eq!(text,"Exports rose for the third month in a row as new factories opened.\n\nOrders doubled in April and increased further in May.");
    for page in [
        WIRE.replacen("N123", "N456", 1),
        WIRE.replacen("Exports rise", "Exports fall", 1),
        WIRE.replacen("April", "June", 1),
        WIRE.replace("\"published_at\"", "\"isPremium\":true,\"published_at\""),
        WIRE.replace("newsDetails", "related"),
        format!("<link rel='canonical' href='https://wire.example/different'>{WIRE}"),
    ] {
        assert!(parse_with_url(&page, url, "").text.is_empty());
    }
    assert!(parse_with_url(WIRE, "https://www.wire.example/N456", "")
        .text
        .is_empty());
}

const POST: &str = r#"<meta property="og:url" content="https://example.org/post/trade">
<meta property="og:type" content="article"><meta property="og:title" content="Quarterly exports rebound">
<meta property="og:description" content="Exports increased twelve percent in the first quarter as regional demand recovered.">
<script type="application/json" id="__NEXT_DATA__">
{"page":"/post/[slug]","query":{"slug":"trade"},"isFallback":false,
"props":{"pageProps":{"preview":false,"post":{"slug":"trade","date":"2026-01-01T00:00:00",
"title":"Quarterly exports rebound","content":"<p><strong>Exports increased twelve percent in the first quarter as regional demand recovered.</strong></p><p>The agency said exports of medical supplies rose faster than sales of machinery.</p>"}}}}</script>"#;

#[test]
fn public_post_requires_matching_route_and_lead() {
    let url = "https://example.org/post/trade";
    assert_eq!(parse_with_url(POST, url, "en").text, BODY);
    for page in [
        POST.replace("\"preview\":false", "\"preview\":true"),
        POST.replace("\"date\":", "\"requiresRegistration\":true,\"date\":"),
        POST.replace("\"date\":", "\"status\":\"draft\",\"date\":"),
        POST.replacen("twelve", "sixteen", 1),
        POST.replace("\"slug\":\"trade\"", "\"slug\":\"oil\""),
        POST.replace("<strong>", "<strong hidden>"),
    ] {
        assert!(parse_with_url(&page, url, "en").text.is_empty());
    }
}

#[test]
fn reject_cross_story_routes_and_stale_state() {
    for (page, url) in [
        (PAGE.to_string(), "https://example.org/previous"),
        (WIRE.to_string(), "https://wrong.example/N123"),
        (POST.to_string(), "https://example.org/post/another"),
        (
            POST.replace(
                "\"date\":",
                "\"url\":\"https://example.org/post/other\",\"date\":",
            ),
            "https://example.org/post/trade",
        ),
        (
            WIRE.replace(
                "\"uuid\":\"N123\",",
                "\"uuid\":\"N123\",\"url\":\"https://www.wire.example/N456\",",
            ),
            "https://www.wire.example/N123",
        ),
    ] {
        assert!(parse_with_url(&page, url, "").text.is_empty(), "{url}");
    }
}

const BY_ID: &str = r#"<title>Daily | Quarterly exports rebound</title>
<meta name="og:type" content="website">
<meta name="og:url" content="https://example.org/economy/42,exports-rebound">
<meta name="og:title" content="Quarterly exports rebound">
<meta name="og:description" content="Exports increased twelve percent in the first quarter as regional demand recovered.">
<h1>Download our mobile app</h1>
<script type="application/json" id="__NEXT_DATA__">
{"page":"/economy/[articleId]","query":{"articleId":"42"},"isFallback":false,
"props":{"pageProps":{"data":{"id":42,"title":"Quarterly exports rebound","datePublic":"2026-12-01T07:10:00",
"lead":"Exports increased twelve percent in the first quarter as regional demand recovered.",
"content":"<p>Analysts attributed the growth in exports to strong demand in South America.</p><p>New contracts accounted for most of the increase, according to the trade minister.</p>"},
"related":[{"content":"A different story."}]}}}
</script>"#;
const BY_ID_URL: &str = "https://example.org/economy/42";
#[test]
fn primary_numeric_article_ignores_app_heading_and_keeps_lead_once() {
    let expected="Exports increased twelve percent in the first quarter as regional demand recovered.\n\nAnalysts attributed the growth in exports to strong demand in South America.\n\nNew contracts accounted for most of the increase, according to the trade minister.";
    for html in [BY_ID.to_owned(),BY_ID.replace(",exports-rebound",""),BY_ID.replace("<p>Analysts","<p>Exports increased twelve percent in the first quarter as regional demand recovered.</p><p>Analysts")]{
 assert_eq!(parse_with_url(&html,BY_ID_URL,"en").text,expected);
 }
}
#[test]
fn numeric_article_requires_page_identity_and_public_content() {
    for page in [
        BY_ID.replace("42,exports", "421,exports"),
        BY_ID.replace("example.org", "another.example"),
        BY_ID.replace("/economy/[", "/news/["),
        BY_ID.replace("\"articleId\":\"42\"", "\"articleId\":\"41\""),
        BY_ID.replace("\"id\":42", "\"id\":43"),
        BY_ID.replace("\"data\":", "\"other\":"),
        BY_ID.replace("\"isFallback\":false", "\"isFallback\":true"),
        BY_ID.replacen("twelve", "eleven", 1),
        BY_ID.replace("\"title\":\"Quarterly", "\"title\":\"Annual"),
        BY_ID.replace("datePublic", "notPublished"),
        BY_ID.replace("Daily | Quarterly", "Daily | Previous"),
        BY_ID.replace("\"id\":42", "\"id\":42,\"protected\":true"),
        BY_ID.replace("\"id\":42", "\"id\":42,\"isPremium\":true"),
        BY_ID.replace("\"data\":", "\"isPreview\":true,\"data\":"),
        BY_ID.replace("<p>Analysts", "<p hidden>Analysts"),
        format!("<link rel='canonical' href='https://example.org/other'>{BY_ID}"),
        format!("<meta name='access' content='paid'>{BY_ID}"),
        format!("{BY_ID}{BY_ID}"),
    ] {
        assert!(
            parse_with_url(&page, BY_ID_URL, "en").text.is_empty(),
            "{page}"
        );
    }
    for url in [
        "",
        "https://other.example/economy/42",
        "https://example.org/economy/43",
    ] {
        assert!(parse_with_url(BY_ID, url, "en").text.is_empty());
    }
}

const DETAIL_URL: &str = "https://example.org/world/789";
const JP_LEAD: &str = "地域の企業と自治体が共同で進めてきた鉄道の延伸計画について、鉄道会社は本日、来年度中に工事を始めると発表した。";
const JP_END: &str = "新駅の建設費用の半分は自治体が負担する。残りの費用については、鉄道会社が社債を発行して資金を調達する。";

fn detailed_page() -> String {
    let date = "2026-12-14T12:00:00+09:00";
    let public = serde_json::json!({
        "@type": "NewsArticle", "url": DETAIL_URL, "headline": "地域経済",
        "isAccessibleForFree": true, "datePublished": date, "description": format!("{JP_LEAD}……")
    });
    let state = serde_json::json!({
        "page": "/world/[id]", "query": {"id": "789"}, "isFallback": false,
        "props": {"pageProps": {"id":"789", "articleDetailData": {"article":{
            "article":{"id":789, "free":true, "created_at":date, "content_summary":format!("{JP_LEAD}…")},
            "all_read":true, "content_html":format!("{JP_LEAD}\n{JP_END}")
        }}, "related": [{"article": {"free":true}, "content_html":"A recommendation rather than the primary report."}]}}
    });
    format!(
        r#"<title>地域経済 - Business</title><meta property="og:title" content="地域経済 - Business">
        <meta name="description" content="{JP_LEAD}……">
        <meta property="og:url" content="{DETAIL_URL}"><meta property="og:description" content="{JP_LEAD}……">
        <script type="application/ld+json">{public}</script>
        <h1>Top stories</h1><article><header><h1>地域経済</h1></header></article>
        <script type="application/json" id="__NEXT_DATA__">{state}</script>"#
    )
}

#[test]
fn published_detail_requires_primary_route_and_three_public_signals() {
    let html = detailed_page();
    let result = parse_with_url(&html, DETAIL_URL, "ja");
    assert_eq!(result.text, format!("{JP_LEAD}\n\n{JP_END}"));
    for (before, after) in [
        ("\"free\":true", "\"free\":false"),
        ("\"all_read\":true", "\"all_read\":false"),
        (
            "\"isAccessibleForFree\":true",
            "\"isAccessibleForFree\":false",
        ),
        ("\"created_at\":", "\"unpublished\":"),
        (
            "\"articleDetailData\":{",
            "\"articleDetailData\":{\"draft\":true,",
        ),
        ("\"id\":789", "\"id\":788"),
        ("\"id\":\"789\"", "\"id\":\"788\""),
        ("/world/[id]", "/other/[id]"),
        ("<h1>地域経済", "<h1>別の地域"),
        ("<article>", "<article hidden>"),
        ("\"content_summary\":\"", "\"content_summary\":\"別の"),
        ("\"content_html\":\"", "\"content_html\":\"別の"),
    ] {
        let changed = html.replacen(before, after, 1);
        assert_ne!(changed, html);
        assert!(
            parse_with_url(&changed, DETAIL_URL, "ja").text.is_empty(),
            "{before}"
        );
    }
}

#[test]
fn free_detail_never_overrides_private_or_stale_state() {
    let html = detailed_page();
    for field in [
        r#""isDeleted":true"#,
        r#""isPublic":false"#,
        r#""status":"private""#,
        r#""requiresLogin":true"#,
        r#""protected":true"#,
        r#""isMembersOnly":true"#,
        r#""headline":"Other report""#,
        r#""url":"https://example.org/world/324""#,
    ] {
        let changed = html.replacen(r#""id":789"#, &format!(r#""id":789,{field}"#), 1);
        assert_ne!(changed, html);
        assert!(
            parse_with_url(&changed, DETAIL_URL, "ja").text.is_empty(),
            "{field}"
        );
    }
    for changed in [
        html.replace("id=\"__NEXT_DATA__\"", "id=\"__NEXT_DATA__\" hidden"),
        html.replacen(JP_LEAD, "Different story", 1),
        html.replace("<article>", "<article class='related'>"),
        html.replace(
            "<script type=\"application/ld+json\"",
            "<script hidden type=\"application/ld+json\"",
        ),
        format!("<link rel='canonical' href='/other'>{html}"),
    ] {
        assert_ne!(changed, html);
        assert!(
            parse_with_url(&changed, DETAIL_URL, "ja").text.is_empty(),
            "{changed}"
        );
    }
}
