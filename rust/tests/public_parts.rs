use emalpha_newspaper::parse_with_url;

const URL: &str = "https://news.example/budget";
const TITLE: &str = "The council approves new bus funding";
const LEAD: &str = "The city council has voted to provide new funding for the local bus company after months of negotiations.";
const FACT: &str = "The operator will introduce three more routes to the central business district starting in February.";
const PAID: &str = "The total expense for the next year has been published in the appendices of the committee report.";

fn mixed() -> String {
    format!(
        r#"<title>{TITLE}</title><meta property="og:title" content="{TITLE}"><meta property="og:url" content="{URL}">
    <script type="application/ld+json">[{{"@type":"NewsArticle","headline":"{TITLE}","mainEntityOfPage":{{"@id":"{URL}"}},
    "isAccessibleForFree":false,"hasPart":[
      {{"@type":"WebPageElement","cssSelector":".first","isAccessibleForFree":true}},
      {{"@type":"WebPageElement","cssSelector":".rest","isAccessibleForFree":false}}]}}]</script>
    <div class="main" id="ad_portal"><article><h1>{TITLE}</h1>
    <div class="preview first"><div><p>{LEAD}</p><p><a href="/transport">The operator</a> will introduce three more routes to the central business district starting in February.</p></div></div>
    <div class="rest"><p>{PAID}</p></div><p>{PAID}</p></article></div>"#
    )
}

fn body(html: &str) -> String {
    parse_with_url(html, URL, "en").text
}

#[test]
fn public_parts_survive_an_article_wide_subscription_flag() {
    let html = mixed();
    for page in [
        html.clone(),
        html.replace(
            "\"headline\":\"The council",
            "\"headline\":\"The\u{00a0}council",
        ),
        html.replace(
            "<div class=\"rest\"",
            "<div data-access='paid' class=\"rest\"",
        ),
        html.replace("first", "opening")
            .replace("rest", "further")
            .replace("ad_portal", "ad-cover-content"),
        html.replace("first", "non-paywall2")
            .replace("class=\"main\"", "class=\"main wide\""),
    ] {
        assert_eq!(body(&page), format!("{LEAD}\n\n{FACT}"));
    }
}

#[test]
fn public_region_does_not_extend_to_another_story_or_restricted_children() {
    let html = mixed();
    for wrapper in [
        "class='rest'",
        "class='related'",
        "data-status='draft'",
        "data-private='true'",
        "data-visibility='private'",
        "data-published='false'",
        "data-status='unpublished'",
        "data-hidden",
        "data-paid='true'",
        "data-article-id='opinion'",
        "data-sponsored='true'",
        "data-story-url='https://news.example/no'",
        "class='paywall'",
        "role='navigation'",
        "hidden",
        "data-access='paid'",
        "data-ad-slot='top'",
        "class='promo'",
    ] {
        let extra = format!("<div {wrapper}><p>{PAID}</p></div>");
        let injected = html.replace(&format!("<p>{LEAD}"), &format!("{extra}<p>{LEAD}"));
        assert_eq!(body(&injected), format!("{LEAD}\n\n{FACT}"), "{wrapper}");
    }
    let injected = html.replace(
        "<p><a",
        &format!("<p>More <span class='rest'>{PAID}</span></p><p><a"),
    );
    assert!(!body(&injected).contains(PAID));
    let other = html.replace(
        &format!("<p>{LEAD}"),
        &format!("<article><p>{PAID}</p></article><p>{LEAD}"),
    );
    assert_eq!(body(&other), format!("{LEAD}\n\n{FACT}"));
}

#[test]
fn conflicting_declarations_do_not_make_a_preview_public() {
    let html = mixed();
    for invalid in [
        html.replace(".first", ".other"),
        html.replace(".first", ".first, .rest"),
        html.replace(".rest", ".first"),
        html.replace("preview first", "preview first rest"),
        html.replace("isAccessibleForFree\":true", "isAccessibleForFree\":false"),
        html.replace("<article>", "<article data-access='private'>"),
        html.replace("<article>", "<article data-published='false'>"),
        html.replace("<article>", "<article data-status='deleted'>"),
        html.replace("<article>", "<article data-visibility='hidden'>"),
        html.replace("<h1>", "<h1 aria-hidden='true'>"),
        html.replace("<script ", "<script hidden "),
        html.replace("\"headline\":", "\"isDraft\":true,\"headline\":"),
        html.replace(
            "\"headline\":\"The council",
            "\"headline\":\"Another council",
        ),
        html.replace("<h1>The council", "<h1>Another council"),
        html.replace("<p>", "<p hidden>"),
        html.replace(
            "<div class=\"preview",
            "<div data-ad-slot='test' class=\"preview",
        ),
        html.replace(
            &format!("\"@id\":\"{URL}\""),
            "\"@id\":\"https://news.example/other\"",
        ),
    ] {
        assert!(body(&invalid).is_empty(), "{invalid}");
    }
    assert!(parse_with_url(&html, "https://news.example/other", "en")
        .text
        .is_empty());
}
