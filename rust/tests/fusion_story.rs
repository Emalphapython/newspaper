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

const REGIONAL: &str = "https://example.org/local/ABCDE12345";
const LIVE: &str = r#"<title>Budget debate</title>
<link rel="canonical" href="https://example.org/news/ABCDE12345/">
<meta property="og:url" content="https://example.org/news/ABCDE12345/">
<meta property="og:type" content="article">
<script type="application/ld+json">{"@type":"NewsArticle","headline":"Budget debate","isAccessibleForFree":true,"mainEntityOfPage":{"@id":"https://example.org/local/ABCDE12345/"},"datePublished":"2026-03-10T05:10:00Z"}</script>
<article><h1>Budget debate</h1><div id="inline-blog-container-48"></div></article>
<aside><h2>More reports</h2></aside>
<script id="fusion-metadata" type="application/javascript">window.Fusion=window.Fusion||{};Fusion.globalContent={
"type":"story","_id":"ABCDE12345","id":"ABCDE12345","isPublished":true,"contentCode":"free",
"headline":"Budget debate","canonicalUrl":"/news/ABCDE12345/","websiteUrl":"/local/ABCDE12345/",
"displayDate":"2026-03-10T05:10:00Z",
"elements":[{"type":"custom_embed","embed":{"id":"48","config":{"tenantKey":"paper","channelId":"48","filter":{"page":1,"search":""}}}}]};
Fusion.lastModified=123;
Fusion.contentCache={"live-blog-posts":{
"{\"channelId\":\"49\",\"tenantKey\":\"paper\"}":{"data":[{"id":3,"articleBody":"Another budget proposal passed in the city across the river."}]},
"{\"channelId\":\"48\",\"tenantKey\":\"wire\"}":{"data":[{"id":4,"articleBody":"The central bank announced a rate increase on the same day."}]},
"{\"channelId\":\"48\",\"tenantKey\":\"paper\"}":{"data":[
{"id":7,"headline":"Final vote","datePublished":"2026-03-10T09:01:00Z","articleBody":"The upper house rejected the proposed levy in a vote of 26 to 24.Read more of this Premium piece below."},
{"id":6,"headline":"Watch the debate","articleBody":null},
{"id":5,"datePublished":"2026-03-10T06:15:00Z","articleBody":"El gobierno propuso un impuesto del 3% sobre las ganancias de las empresas."}
]}}};</script>"#;

#[test]
fn regional_live_blog_uses_only_the_declared_channel_and_original_publication() {
    let article = parse_with_url(LIVE, REGIONAL, "es");
    assert_eq!(article.title, "Budget debate");
    assert_eq!(article.text, "Final vote\nThe upper house rejected the proposed levy in a vote of 26 to 24.\n\nEl gobierno propuso un impuesto del 3% sobre las ganancias de las empresas.");
    assert_eq!(
        article.publish_date.as_deref(),
        Some("2026-03-10T05:10:00+00:00")
    );
    assert_eq!(
        parse_with_url(&LIVE.replace("/local/", "/news/"), URL, "es").text,
        article.text
    );
}

#[test]
fn ambiguous_or_hidden_updates_cannot_replace_the_primary_story() {
    for (from, to) in [
        ("\"websiteUrl\":\"/local/", "\"websiteUrl\":\"/foreign/"),
        ("\"id\":\"ABCDE12345\"", "\"id\":\"OTHER12345\""),
        (
            "\"headline\":\"Budget debate\",\"canonicalUrl\"",
            "\"headline\":\"Other topic\",\"canonicalUrl\"",
        ),
        ("example.org/local/", "wire.example.org/local/"),
        ("\"displayDate\":\"2026", "\"displayDate\":\"2025"),
        ("\"contentCode\":\"free\"", "\"contentCode\":\"premium\""),
        (
            "\"isAccessibleForFree\":true",
            "\"isAccessibleForFree\":false",
        ),
        ("\"isPublished\":true", "\"isPublished\":false"),
        ("\"tenantKey\":\"paper\"", "\"tenantKey\":\"missing\""),
        ("\"page\":1", "\"page\":2"),
        ("\"search\":\"\"", "\"search\":\"filter\""),
        ("\"id\":\"48\"", "\"id\":\"49\""),
        ("container-48", "container-49"),
        ("<h1>Budget debate", "<h1>Other debate"),
        ("<div id=", "<div hidden id="),
        ("<div id=", "<div data-article-id='unrelated' id="),
        (
            r#""id":"48","config""#,
            r#""id":"48","url":"other","config""#,
        ),
        (r#""id":7"#, r#""id":7,"channelId":"49""#),
        (r#""id":7"#, r#""id":7,"tenantKey":"other""#),
        (
            r#"{"live-blog-posts":"#,
            r#"{"contentCode":"paid","live-blog-posts":"#,
        ),
        ("<div id=", "<div role='tabpanel' data-state='inactive' id="),
        ("<div id=", "<div popover id="),
        ("<div id=", "<div data-story-url='/other' id="),
        ("<div id=", "<div data-article-url='/other' id="),
        (
            "<h1>Budget debate</h1>",
            "<article><h1>Budget debate</h1></article>",
        ),
        (
            "<h1>Budget debate</h1>",
            "<h1><a href='/other'>Budget debate</a></h1>",
        ),
        ("Fusion.globalContent=", "/*;Fusion.globalContent="),
        (
            "Fusion.globalContent=",
            "if (false) {;Fusion.globalContent=",
        ),
        (
            "Fusion.lastModified=123;",
            r#"Fusion.globalContentConfig={"query":{"uri":"/other"}};"#,
        ),
        (
            r#"{"live-blog-posts":"#,
            r#"{"live-blog-posts":{},"live-blog-posts":"#,
        ),
        (
            r#""elements":["#,
            r#""elements":[{"type":"text","content":"Another report."},"#,
        ),
        (
            "</article>",
            "<div id='inline-blog-container-48'></div></article>",
        ),
        (
            "</article>",
            "</article><article><h1>Additional report</h1></article>",
        ),
        ("\"id\":7", "\"id\":5"),
        ("\"id\":7", "\"id\":7,\"isPrivate\":true"),
        ("\"id\":7", "\"id\":7,\"isDeleted\":true"),
        ("\"id\":7", "\"id\":7,\"access\":\"paid\""),
        ("The upper house", "<div hidden>The upper house</div>"),
        ("Fusion.contentCache=", "//Fusion.contentCache="),
        ("}}};</script>", "}}}.modify();</script>"),
    ] {
        let changed = LIVE.replace(from, to);
        assert_ne!(changed, LIVE, "{from}");
        let result = parse_with_url(&changed, REGIONAL, "es");
        assert!(
            !result.text.contains("upper house") && !result.text.contains("El gobierno"),
            "{from} {:?}",
            result.text
        );
        assert!(result.publish_date.is_none(), "{from}");
    }
    for wrong in [
        URL,
        "https://other.org/local/ABCDE12345",
        "https://example.org/local/ABCDE12345?x=2",
    ] {
        assert!(!parse_with_url(LIVE, wrong, "en")
            .text
            .contains("upper house"));
    }
    let report = LIVE.replace(
        "</article>",
        &format!("<p>{INTRO}</p><p>{FACT}</p></article>"),
    );
    assert_eq!(
        parse_with_url(&report, REGIONAL, "en").text,
        format!("{INTRO}\n\n{FACT}")
    );
}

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

fn public_reprint() -> String {
    public_story()
        .replace(&format!("href=\"{URL}/\""),"href=\"https://wire.example/markets/earnings\"")
        .replace(r#""contentCode":"free""#,r#""contentCode":"free","id":"ABCDE12345","syndicatedCanonicalUrl":"https://wire.example/markets/earnings""#)
}

#[test]
fn the_canonical_article_can_be_the_declared_original_on_a_different_site() {
    let page = public_reprint();
    for url in [URL.to_owned(), format!("{URL}/")] {
        let parsed = parse_with_url(&page, &url, "en");
        assert_eq!(parsed.title, "Annual income report");
        assert_eq!(parsed.text, format!("{INTRO}\n\nAfter inflation\n\n{FACT}"));
    }
}

#[test]
fn an_unconfirmed_reprint_cannot_supply_a_continuation() {
    let sample = public_reprint();
    for page in [
        sample.replace("syndicatedCanonicalUrl", "otherUrl"),
        sample.replacen("wire.example/markets", "wire.example/business", 1),
        sample.replace(
            "https://wire.example/markets/earnings",
            "https://wire.example/",
        ),
        sample.replace(
            "https://wire.example/markets/earnings",
            "https://example.org/foreign/report",
        ),
        sample.replace(
            "https://wire.example/markets/earnings",
            "https://wire.example/markets?other=1",
        ),
        sample.replace(
            "https://wire.example/markets/earnings",
            "https://user@wire.example/markets/earnings",
        ),
        sample.replace(r#""id":"ABCDE12345""#, r#""id":"ZZZZZ12345""#),
        sample.replace(r#""isPublished":true"#, r#""isPublished":false"#),
        sample.replace(r#""contentCode":"free""#, r#""contentCode":"premium""#),
        sample.replace("\"true\"", "\"False\""),
        sample.replace("<article>", "<article data-private='true'>"),
        sample.replace("<h1>", "<h1 hidden>"),
        sample.replace("<h1>", "<h1>Different "),
        sample.replace("<h1>", "<h1>First story</h1><h1>"),
        sample.replace("<p>", "<p>No agreement on the latest figures. "),
        sample.replace(
            "</article>",
            "</article><link rel='canonical' href='https://elsewhere.example/report'>",
        ),
        sample.replace(
            r#""id":"ABCDE12345""#,
            r#""id":"ABCDE12345","isPrivate":true"#,
        ),
        sample.replace(r#""type":"header""#, r#""type":"header","isDeleted":true"#),
    ] {
        let parsed = parse_with_url(&page, URL, "en");
        assert!(!parsed.text.contains(FACT), "{page}");
    }
    assert!(
        !parse_with_url(&sample, "https://example.org/news/other", "en")
            .text
            .contains(FACT)
    );
}

#[test]
fn a_public_alias_needs_the_same_visible_facts_and_active_source() {
    let sample = public_reprint();
    let shown = "The proposed increase was 6 percent, pending a public vote on Thursday.";
    let hidden = shown.replace("6 percent", "16 percent");
    let omitted = sample.replace(&format!("<p>{INTRO}</p>"), &format!("<p>{INTRO}</p><p><span class='ellipsis'>The proposed increase was </span><span hidden>1</span>6 percent, pending a public vote on Thursday.</p>"))
        .replace(r#"{"type":"raw_html""#, &format!(r#"{{"type":"text","content":"{hidden}"}},{{"type":"raw_html""#));
    for page in [
        omitted,
        sample.replace(
            "<h1>Annual income report",
            "<h1><a href='/other'>Annual income report</a>",
        ),
        sample.replace("<p>", "<p data-story-url='/elsewhere'>"),
        sample.replace("<p>", "<p data-requires-subscription='true'>"),
        sample.replace("<p>", "<p itemprop='comment'>"),
        sample.replace("<p>", "</article><article><p>"),
        sample
            .replace("||{};Fusion", "||{};/*;Fusion")
            .replace("Fusion.cache={};", "Fusion.cache={};*/"),
        sample.replace(
            "id=\"fusion-metadata\"",
            "data-private='true' id=\"fusion-metadata\"",
        ),
        sample.replace(
            "type=\"application/ld+json\"",
            "data-private='true' type=\"application/ld+json\"",
        ),
        sample.replace(
            r#""@id":"#,
            r#""url":"https://example.org/another/","@id":"#,
        ),
        sample.replace(
            r#""isPublished":true"#,
            r#""isPublished":true,"isMembersOnly":true"#,
        ),
        sample.replace(
            "</article>",
            &format!("<div data-private='true'>{FACT}</div></article>"),
        ),
    ] {
        let parsed = parse_with_url(&page, URL, "en");
        assert_ne!(page, sample);
        assert!(!parsed.text.contains(FACT), "{}", parsed.text);
    }
}

#[test]
fn a_public_clipped_lead_must_match_the_entire_first_paragraph() {
    let lead = format!("{INTRO} Official figures were published on Friday.");
    let page = public_reprint()
        .replace(INTRO, &lead)
        .replace(&format!("<p>{lead}</p>"), &format!("<p><span class='ellipsis'>{INTRO}</span><span style='display:none'> Official figures were published on Friday.</span></p>"));
    assert_eq!(
        parse_with_url(&page, URL, "en").text,
        format!("{lead}\n\nAfter inflation\n\n{FACT}")
    );
    let edited = page.replacen("published on Friday", "published on Saturday", 1);
    assert!(!parse_with_url(&edited, URL, "en").text.contains(FACT));
}

#[test]
fn a_different_configured_story_cannot_extend_a_public_reprint() {
    let sample = public_reprint();
    for (path, allowed) in [
        ("/news/ABCDE12345/", true),
        ("/news/an-older-version", false),
    ] {
        let page = sample.replace(
            "Fusion.cache={}",
            &format!(r#"Fusion.globalContentConfig={{"query":{{"uri":"{path}"}}}}"#),
        );
        assert_ne!(page, sample);
        let parsed = parse_with_url(&page, URL, "en");
        assert_eq!(parsed.text.contains(FACT), allowed, "{path}");
    }
}

#[test]
fn a_reprint_cannot_resolve_a_conflicting_amount_revision_or_route() {
    let template = public_reprint();
    let amount = "The contractor received $6 million";
    let extra = " less than the $7 million it requested.";
    let short = template.replace(INTRO, amount).replace(
        &format!(r#""content":"{amount}""#),
        &format!(r#""content":"{amount}{extra}""#),
    );
    let hidden_digit = template
        .replace("After inflation", "The council approved a $16 million bond issue.")
        .replace("</article>", "<p><a href='/bond'>The council approved a $<span style='display:none'>1</span>6 million bond issue.</a></p></article>");
    let source = "<script id=\"fusion-metadata\"";
    for page in [
        short, hidden_digit,
        template.replace("Fusion.cache={}", r#"Fusion.globalContentConfig = {"query":{"uri":"/other"}}"#),
        template.replace("Fusion.cache={}", r#"Fusion.globalContentConfig={};Fusion.globalContentConfig={"query":{"uri":"/other"}}"#),
        template.replace("Daily headlines from the capital and the regions.", "Correction: The report was withdrawn and its figures are invalid."),
        template.replace(source, &format!("<section data-deleted='true'>{source}")),
        template.replace(source, &format!("<section data-article-url='/other'>{source}")),
        template.replace(source, &format!("{source} data-article-id='OTHER00000'")),
        template.replace(r#""@type":"NewsArticle""#,r#""@type":"NewsArticle","articleBody":"A correction withdrew the estimates for September.""#),
        template.replace(r#""type":"story""#, r#""type":"story","additional_properties":{"isMembersOnly":true}"#),
    ] {
        assert_ne!(page, template);
        let body = parse_with_url(&page, URL, "en").text;
        assert!(!body.contains(FACT), "{body}");
    }
}

#[test]
fn explicit_denials_apply_to_all_tags_that_carry_public_preview_text() {
    let sample = public_reprint();
    for attr in [
        "data-deleted='true'",
        "data-private='true'",
        "data-paywall='true'",
        "class='subscriber-only'",
    ] {
        let page = sample.replace(
            "</article>",
            &format!("<span {attr}>{FACT}</span></article>"),
        );
        let text = parse_with_url(&page, URL, "en").text;
        assert!(!text.contains(FACT), "{attr} {text}");
    }
}

#[test]
fn a_deleted_or_foreign_duplicate_does_not_confirm_a_public_continuation() {
    let page = public_reprint().replace("<figure><figcaption>Daily headlines from the capital and the regions.</figcaption></figure>", "");
    let tail =
        format!("<p style='display:none'>After inflation</p><p style='display:none'>{FACT}</p>");
    let with = |copy: &str| page.replace("</article>", &format!("{copy}</article>"));
    for region in [
        format!("<del>{tail}</del>"),
        format!("<div data-article-url='/other'>{tail}</div>"),
        format!("<div style='text-decoration:line-through'>{tail}</div>"),
        tail.replace("<p ", "<p data-story-url='/other' "),
    ] {
        assert_eq!(parse_with_url(&with(&region), URL, "en").text, INTRO);
    }
    assert_eq!(
        parse_with_url(&with(&tail), URL, "en").text,
        format!("{INTRO}\n\nAfter inflation\n\n{FACT}")
    );
}
