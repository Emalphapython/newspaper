use emalpha_newspaper::parse_with_url;

const URL: &str = "https://news.example/region/bridge";
const TITLE: &str = "River bridge set to reopen next spring";
const INTRO: &str =
    "The new bridge across the river will open for traffic next spring after two years of repairs.";
const MORE: &str =
    "Engineers will complete a final inspection of the road and the new footpath in March.";
const LAST: &str =
    "The last ferry will leave the port an hour before the first cars cross the new bridge.";
const OTHER: &str =
    "The local team left for an international tournament with a new goalkeeper on the bench.";

fn page() -> String {
    let sport = format!("<p>{OTHER}</p>").repeat(12);
    format!(
        r#"<title>{TITLE} | Daily</title><link rel="canonical" href="{URL}">
        <meta property="og:title" content="{TITLE} | Daily">
        <meta property="og:type" content="article"><meta property="og:url" content="{URL}">
        <meta property="og:description" content="{INTRO}">
        <script type="application/ld+json">{{"@type":"NewsArticle","headline":"{TITLE}","mainEntityOfPage":{{"@id":"{URL}"}}}}</script>
        <main><h1>Region</h1><!--$?--><template id="B:0"></template><!--/$--></main>
        <div hidden id="S:0"><div role="tabpanel" data-state="active">
        <div><h3><a href="/region/weather">Weekend weather</a></h3><div><p>Rain is expected by noon.</p></div></div>
        <div><h3><a href="/region/bridge">{TITLE}</a></h3>
        <div><p>{INTRO} Officials confirmed the date on Friday.</p><p>{MORE}</p>
        <h3>Ferry schedule</h3><p>{LAST}</p></div><p><a href="/policy">Editorial policy</a></p></div>
        <div><h3><a href="/region/sport">Team leaves for the finals</a></h3><div>{sport}</div></div>
        </div></div><script>$RC("B:0","S:0")</script>"#
    )
}

#[test]
fn a_completed_feed_can_contain_several_full_reports() {
    let html = page();
    let expected = format!(
        "{INTRO} Officials confirmed the date on Friday.\n\n{MORE}\n\nFerry schedule\n\n{LAST}"
    );
    let sport = format!("<p>{OTHER}</p>").repeat(12);
    for source in [
        html.clone(),
        html.replace(&sport, "<p>Team arrives.</p>")
            .replace("<p>Rain is expected by noon.</p>", &sport),
        html.replace("href=\"/region/bridge\"", &format!("href=\"{URL}\"")),
    ] {
        let article = parse_with_url(&source, URL, "en");
        assert_eq!(article.title, TITLE);
        assert_eq!(article.text, expected);
    }
}

#[test]
fn an_ambiguous_or_restricted_entry_cannot_redirect_the_selection() {
    let html = page();
    for invalid in [
        html.replace("href=\"/region/bridge\"", "href=\"/region/other\""),
        html.replace("/region/sport", "/region/bridge/2"),
        html.replace("/region/weather", "/region/bridge"),
        html.replace("<title>", "<base href='https://other.example'><title>"),
        html.replace("<title>", "<title>Correction to "),
        html.replace(
            "<h3><a href=\"/region/sport",
            "<h3 hidden><a href=\"/region/sport",
        ),
        html.replace(
            "<div><p>The new bridge",
            "<div data-article-url='/region/other'><p>The new bridge",
        ),
        html.replace(
            "<div><p>The new bridge",
            "<div role='tabpanel' data-state='inactive'><p>The new bridge",
        ),
        html.replace(
            "<div><p>The local team",
            "<div itemprop='articleBody'><p>The local team",
        ),
        html.replace(
            &format!("\"@id\":\"{URL}\""),
            "\"@id\":\"https://news.example/other\"",
        ),
        html.replace("<title>", "<link rel='next' href='/region/sport'><title>"),
        html.replace(
            "<div><p>The local team",
            &format!("<div><p>{INTRO}</p><p>The local team"),
        ),
        html.replace(&format!("{TITLE}</a>"), "Different story</a>"),
        html.replace("content=\"The new bridge", "content=\"Last year's bridge"),
        html.replace("\"headline\":\"", "\"headline\":\"Updated "),
        html.replace(
            "<h3><a href=\"/region/bridge",
            "<h3 hidden><a href=\"/region/bridge",
        ),
        html.replace(
            "<div><p>The new bridge",
            "<div data-status='draft'><p>The new bridge",
        ),
        html.replace(
            &format!("<p>{MORE}</p>"),
            &format!("<p><span data-private='true'>{MORE}</span></p>"),
        ),
        html.replace("data-state=\"active\"", "data-state=\"inactive\""),
    ] {
        assert_ne!(html, invalid);
        let text = parse_with_url(&invalid, URL, "en").text;
        assert!(
            text.contains(OTHER) && !text.contains(LAST),
            "{invalid}\n{text}"
        );
    }
    assert!(parse_with_url(&html.replace("$RC(", "$RX("), URL, "en")
        .text
        .is_empty());
}

#[test]
fn a_competing_permalink_cannot_overrule_an_explicit_ownership_claim() {
    let correction = "Correction. The final cost will be $1.2 million after an independent review.";
    for attr in [
        "data-story-url",
        "data-article-url",
        "data-page-url",
        "itemid",
        "data-url",
    ] {
        let html = page().replace(
            "finals</a></h3><div>",
            &format!("finals</a></h3><div {attr}='{URL}'><p>{correction}</p>"),
        );
        let text = parse_with_url(&html, URL, "en").text;
        assert!(text.contains(correction), "{attr} {text}");
    }
}

#[test]
fn the_page_record_can_disallow_recovery() {
    let html = page().replace("\"@id\":", "\"isMembersOnly\":true,\"@id\":");
    assert!(!parse_with_url(&html, URL, "en").text.contains(INTRO));
}
