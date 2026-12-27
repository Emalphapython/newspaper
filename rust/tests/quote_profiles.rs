use emalpha_newspaper::parse_with_url;
use serde_json::json;

const URL: &str = "https://daily.example/trust";
const PROFILE: &str = "Solar Trust operates a hundred solar installations across five countries. Each share represents a stake in the facilities and their future power sales.";

fn dashboard() -> String {
    let mut items = Vec::new();
    let mut rows = String::new();
    for i in 1..=18 {
        items.push(json!({"@type":"ListItem","url":format!("{URL}/{i}"),"item":{"name":format!("Other {i}")}}));
        rows.push_str(&format!(
            "<li><a href='/trust/{i}'>Other {i}</a><span>€17.2</span><span>{i}%</span></li>"
        ));
    }
    let data = json!({"@graph":[
        {"@type":"WebPage","url":URL,"about":{"@id":"#asset"}},
        {"@type":"Thing","url":URL,"@id":"#asset","name":"Solar Trust","description":PROFILE},
        {"@type":"ItemList","itemListElement":items}
    ]});
    format!(
        "<meta property='og:url' content='{URL}'>
        <title>Solar Trust daily market prices</title>
        <script type='application/ld+json'>{data}</script>
        <main><section><h1>Solar Trust daily market prices</h1></section>
        <section><h2>Solar Trust</h2><section><h3>About Solar Trust</h3>
        <div>{PROFILE}</div></section></section>
        <section><ul>{rows}</ul></section></main>"
    )
}

#[test]
fn public_subject_profile_precedes_the_original_prices() {
    let page = dashboard();
    for currency in ["€", "$", "¥", "₩"] {
        let page = page.replace('€', currency);
        let original = parse_with_url(&page.replace("ItemList", "Control"), URL, "en");
        assert_eq!(original.text.matches('%').count(), 18);
        let result = parse_with_url(&page, URL, "en");
        assert_eq!(result.text, format!("{PROFILE}\n\n{}", original.text));
    }
}

#[test]
fn lists_of_different_assets_can_be_the_main_subject_of_an_index() {
    let page = dashboard()
        .replace("Solar Trust", "Solar Index")
        .replace("daily market prices", "daily constituent prices")
        .replace("\"@type\":\"ItemList\"", "\"@type\":\"ItemList\",\"@id\":\"#prices\",\"name\":\"Solar Index daily constituent prices\"");
    let quotes = parse_with_url(&page.replace("ItemList", "Control"), URL, "en").text;
    assert_eq!(quotes.matches('%').count(), 18);
    let explicit = page.replace(
        "\"about\":",
        "\"mainEntity\":{\"@id\":\"#prices\"},\"about\":",
    );
    assert_eq!(parse_with_url(&explicit, URL, "en").text, quotes);
    assert!(parse_with_url(&page, URL, "en").text.ends_with(&quotes));
}

#[test]
fn a_price_page_must_identify_one_public_subject_and_link_to_its_peers() {
    let page = dashboard();
    for bad in [
        page.replace("Solar Trust daily", "Solar Trustee daily"),
        page.replace("<script", "<section hidden><script")
            .replace("</script>", "</script></section>"),
        page.replace("<div>", "<details><div>")
            .replace("</div>", "</div></details>"),
        page.replace("<div>", "<div data-requires-login='true'>"),
        page.replace("<main>", "<body data-is-public='false'><main>"),
        page.replace("<main>", "<body style='opacity:0'><main>"),
        page.replace(
            "\"@type\":\"Thing\"",
            "\"@type\":\"Thing\",\"isMembersOnly\":true",
        ),
        page.replace("<h1>", "<h1 data-private='true'>"),
        page.replace(
            "<main>",
            "<main><article><p>The trust reported a net loss.</p></article>",
        ),
        page.replace(
            "\"@type\":\"WebPage\"",
            "\"@type\":\"WebPage\",\"mainEntity\":{\"@type\":\"Article\"}",
        ),
        page.replace("\"about\":{", "\"about\":{\"requiresLogin\":true,"),
        page.replace("#asset", "https://daily.example/wrong#asset"),
        page.replace("href='/trust/7'", "href='/trust#prices'"),
        page.replace(
            "\"item\":{",
            "\"item\":{\"url\":\"https://daily.example/trust\",",
        ),
    ] {
        assert!(
            !parse_with_url(&bad, URL, "en").text.contains(PROFILE),
            "{bad}"
        );
    }
}

#[test]
fn keep_the_selection_if_identity_or_visibility_is_uncertain() {
    let page = dashboard();
    for bad in [
        page.replace("<div>", "<div hidden>"),
        page.replace("<div>", "<div data-private='true'>"),
        page.replace("<div>", "<div data-symbol='OTHER'>"),
        page.replace("<div>", "<div data-instrument='OTHER'>"),
        page.replace("<div>", "<div data-url='https://daily.example/different'>"),
        page.replace("<div>", "<div class='comments'>"),
        page.replace("<div>", "<div aria-hidden='true'>"),
        page.replace("<div>", "<div data-sponsored='true'>"),
        page.replace("<div>", "<div data-status='deleted'>"),
        page.replace(&format!("<div>{PROFILE}"), "<div>Visible excerpt only."),
        page.replace("\"about\":", "\"mentions\":"),
        page.replace(
            "\"@type\":\"Thing\"",
            "\"@type\":\"Thing\",\"isAccessibleForFree\":false",
        ),
        page.replace(
            "\"@type\":\"Thing\"",
            "\"@type\":\"Thing\",\"isPrivate\":true",
        ),
        page.replace("\"name\":\"Other 9\"", "\"name\":\"Different asset\""),
        page.replace("\"name\":\"Solar Trust\"", "\"name\":\"Other 9\""),
        page.replace("<h1>Solar Trust", "<h1>Other 9"),
        page.replace("<title>", "<link rel='canonical' href='/other'><title>"),
        page.replace("Other 9</a>", "Solar Trust</a>"),
        page.replace(
            "Other 9</a>",
            "Revenue rose 20 percent after a new mine opened.</a>",
        ),
    ] {
        let result = parse_with_url(&bad, URL, "en");
        assert!(!result.text.contains(PROFILE), "{bad}");
    }
    assert!(!parse_with_url(&page, "https://daily.example/wrong", "en")
        .text
        .contains(PROFILE));
}
