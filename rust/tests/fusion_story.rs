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

const INTRO: &str = "The national accounts show a rise in household incomes this quarter.";
const FACT: &str = "Real wages rose 3.4% in the year to September.";

fn public_story() -> String {
    format!(
        r#"<title>Annual income report</title>
    <link rel="canonical" href="{URL}/"><meta property="og:url" content="{URL}/">
    <meta property="og:type" content="article">
    <script type="application/ld+json">{{"@type":"NewsArticle","headline":"Annual income report","isAccessibleForFree":"true","mainEntityOfPage":{{"@id":"{URL}/"}}}}</script>
    <script type="application/ld+json">[{{"@type":"VideoObject","isAccessibleForFree":"true"}}]</script>
    <article><h1>Annual income report</h1>
    <figure><figcaption>Daily headlines from the capital and the regions.</figcaption></figure>
    <p>{INTRO}</p><div class="paywall-banner">Subscribe for updates</div></article>
    <script id="fusion-metadata" type="application/javascript">window.Fusion=window.Fusion||{{}};Fusion.globalContent={{
       "type":"story","_id":"ABCDE12345","isPublished":true,"contentCode":"free",
       "headline":"Annual income report","canonicalUrl":"/news/ABCDE12345/","websiteUrl":"/news/ABCDE12345/",
       "elements":[{{"type":"text","content":"{INTRO}"}},
       {{"type":"raw_html","content":"Join our mailing list"}},
       {{"type":"header","content":"<b>After inflation</b>"}},
       {{"type":"text","content":"Real wages rose <a href='/data'>3.4%</a> in the year to September."}}]
    }};Fusion.cache={{}};</script>"#
    )
}

#[test]
fn public_story_continues_beyond_caption_and_intro() {
    let page = public_story();
    let a = parse_with_url(&page, URL, "en");
    assert_eq!(a.text, format!("{INTRO}\n\nAfter inflation\n\n{FACT}"));
    assert_eq!(a.title, "Annual income report");
}

#[test]
fn a_linked_opening_must_also_appear_in_the_visible_story() {
    let opening =
        "The quarterly review covers the largest manufacturers and companies across the region.";
    let linked = format!(r#"<p><a href="/review">{opening}</a></p>"#);
    let page = public_story()
        .replace("<p>", &format!("{linked}<p>"))
        .replace(
            r#""elements":["#,
            &format!(r#""elements":[{{"type":"text","content":"{opening}"}}, "#),
        );
    assert_eq!(
        parse_with_url(&page, URL, "en").text,
        format!("{opening}\n\n{INTRO}\n\nAfter inflation\n\n{FACT}")
    );
    for absent in [
        page.replace(&linked, ""),
        page.replace(&linked, &format!("<aside>{linked}</aside>")),
        page.replace(&linked, &format!("<div hidden>{linked}</div>")),
    ] {
        assert!(!parse_with_url(&absent, URL, "en").text.contains(FACT));
    }
}

#[test]
fn keep_the_preview_on_conflicting_or_restricted_state() {
    let page = public_story();
    for invalid in [
        page.replace(r#""free""#, r#""premium""#),
        page.replace(r#""isPublished":true"#, r#""isPublished":false"#),
        page.replace(r#""true""#, r#""False""#),
        page.replace(
            r#""type":"header""#,
            r#""type":"header","access":"private""#,
        ),
        page.replace(
            "Annual income report\",\"canonicalUrl",
            "Other report\",\"canonicalUrl",
        ),
        page.replace("/news/ABCDE12345/\",\"websiteUrl", "/other/\",\"websiteUrl"),
        page.replace(
            "<p>",
            "<p>Local figures were revised after a separate audit.</p><p>",
        ),
        page.replace("3.4%</a>", "3.4%</a><span hidden>Private</span>"),
        page.replace("<article>", "<article class='paywall'>"),
        page.replace(
            r#""content":"The national accounts show a rise"#,
            r#""content":"The national accounts show no rise"#,
        ),
    ] {
        let text = parse_with_url(&invalid, URL, "en").text;
        assert!(text.contains(INTRO) && !text.contains("3.4%"), "{text}");
    }
}
