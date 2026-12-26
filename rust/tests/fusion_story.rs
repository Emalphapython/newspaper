use emalpha_newspaper::parse_with_url;
const URL: &str = "https://example.org/news/ABCDE12345";
const PAGE: &str = r#"<meta property="og:type" content="article"><meta property="og:title" content="Exports rebound"><meta property="og:url" content="https://example.org/news/ABCDE12345/"><link rel="canonical" href="https://example.org/news/ABCDE12345/">
<div data-fusion-message="Could not render component [layouts:article]"></div>
<script id="fusion-metadata" type="application/javascript">window.Fusion=window.Fusion||{};Fusion.globalContent={"type":"story","subtype":"default","_id":"ABCDE12345","canonical_url":"/news/ABCDE12345/","website_url":"/news/ABCDE12345/","first_publish_date":"2025-03-01T12:00:00Z","headlines":{"basic":"Exports rebound"},"content_elements":[{"type":"text","content":"Exports rose this quarter after three consecutive months of falling sales overseas."},{"type":"image","content":"Advertisement"},{"type":"text","content":"The agency said shipments of steel and aluminium led the increase in demand."}]};</script>"#;
#[test]
fn failed_layout() {
    assert_eq!(parse_with_url(PAGE,URL,"en").text,"Exports rose this quarter after three consecutive months of falling sales overseas.\n\nThe agency said shipments of steel and aluminium led the increase in demand.");
}
#[test]
fn reject_ambiguous_or_restricted() {
    for page in [
        PAGE.replace("layouts:article", "layouts:list"),
        PAGE.replace("\"_id\":", "\"paywall\":true,\"_id\":"),
        PAGE.replace("\"content\":", "\"access\":\"paid\",\"content\":"),
        PAGE.replace("\"basic\":\"Exports", "\"basic\":\"Imports"),
        PAGE.replace("};</script>", "}.mutate();</script>"),
    ] {
        assert!(parse_with_url(&page, URL, "en").text.is_empty());
    }
    assert!(parse_with_url(PAGE, "https://example.org/other", "en")
        .text
        .is_empty());
}

#[test]
fn allow_simple_emphasis_and_long_single_dispatches() {
    let one = PAGE
        .replace(
            r#""},{"type":"image","content":"Advertisement"},{"type":"text","content":""#,
            " The government published the revised figures after the last reporting period ended. ",
        )
        .replace("Exports rose", "<b>Exports</b> rose");
    let body = parse_with_url(&one, URL, "en").text;
    assert!(body.starts_with("Exports rose") && body.ends_with("in demand."));
    assert!(parse_with_url(&one.replace("<b>", "<b hidden>"), URL, "en")
        .text
        .is_empty());
}

#[test]
fn no_registered_or_pro_stories() {
    for flag in ["requiresRegistration", "isPro"] {
        let page = PAGE.replace("\"_id\":", &format!("\"{flag}\":true,\"_id\":"));
        assert!(parse_with_url(&page, URL, "en").text.is_empty());
    }
}

#[test]
fn ignore_empty_story_blocks() {
    let padded = PAGE.replace(
        r#""type":"image","content":"Advertisement""#,
        r#""type":"text","content":"   ""#,
    );
    assert_eq!(
        parse_with_url(&padded, URL, "en").text,
        parse_with_url(PAGE, URL, "en").text
    );
}
