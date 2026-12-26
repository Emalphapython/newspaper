use emalpha_newspaper::parse_with_url;
use serde_json::json;

const BODY: &str = "The city council met on Monday to discuss the future of the library. The mayor said the work would begin in the spring.";

fn extract(field: serde_json::Value) -> String {
    let mut item = json!({"@type":"NewsArticle","headline":"Daily city report","articleBody":BODY});
    item.as_object_mut()
        .unwrap()
        .extend(field.as_object().unwrap().clone());
    let page = format!(
        r#"<title>Daily city report</title>
        <meta property="og:url" content="https://example.com/today">
        <link rel="canonical" href="https://example.com/today/">
        <script type="application/ld+json">{item}</script>"#
    );
    parse_with_url(&page, "https://example.com/go/42", "en").text
}

#[test]
fn recurring_headline_cannot_identify_an_older_report() {
    for field in [
        json!({"url":"https://example.com/yesterday"}),
        json!({"mainEntityOfPage":{"@id":"https://example.com/yesterday#webpage"}}),
        json!({"mainEntityOfPage":"https://example.com/yesterday"}),
    ] {
        assert_eq!(extract(field), "");
    }
}

#[test]
fn redirects_and_incomplete_identifiers_are_not_conflicts() {
    for field in [
        json!({"url":"https://example.com/today/?utm_source=mail"}),
        json!({"mainEntityOfPage":{"@id":"https://example.com/today#webpage"}}),
        json!({"url":"https://example.com/"}),
        json!({"url":"#article"}),
        json!({"publisher":{"url":"https://example.com/about"}}),
    ] {
        assert_eq!(extract(field), BODY);
    }
}

#[test]
fn canonical_path_can_escape_unicode_bytes() {
    let page = format!(
        r#"<title>Daily city report</title>
        <meta property="og:url" content="https://example.com/%D9%82/news">
        <link rel="canonical" href="https://example.com/%D9%82/news">
        <script type="application/ld+json">{{"@type":"NewsArticle","headline":"Daily city report","articleBody":"{BODY}","url":"https://example.com/ق/news"}}</script>"#
    );
    let text = |html: &str| parse_with_url(html, "https://example.com/redirect", "en").text;
    assert_eq!(text(&page), BODY);
    assert!(text(&page.replace("ق/news", "ق/old")).is_empty());
    assert!(text(&page.replace("ق/news", "ق%2Fnews")).is_empty());
}
