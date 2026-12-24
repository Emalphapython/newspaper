use emalpha_newspaper::parse_with_url;
const URL: &str = "https://example.org/story";
const TITLE: &str = "The central bank announces new figures";
const START:&str="The central bank published the latest figures on the cost of housing and transport across the region. The cost of housing has continued to rise this year.";
const END: &str = "The committee is expected to publish its next report on the last Friday in May.";
#[test]
fn public_component_belongs_to_the_current_url() {
    let html = format!(
        r#"<title>{TITLE}</title><article-component :article='{{"title":"{TITLE}","status":1,"sponsored":0,"url":"{URL}","body":"<p>{START}</p><p>{END}</p>"}}'></article-component>"#
    );
    assert!(parse_with_url(&html, URL, "en").text.contains(END));
    let menu = format!("{html}<article><p>What To Read Next</p></article>");
    assert!(parse_with_url(&menu, URL, "en").text.contains(END));
    for bad in [
        html.replace(URL, "https://example.org/other"),
        html.replace("status\":1", "status\":0"),
        html.replace("status\":1", "isLocked\":1,\"status\":1"),
        html.replace("sponsored\":0", "sponsored\":1"),
        html.replace("\"status\"", "\"isLocked\":true,\"status\""),
        html.replace("<article-component", "<template><article-component"),
    ] {
        assert!(parse_with_url(&bad, URL, "en").text.is_empty());
    }
}
#[test]
fn verified_public_financial_digest_over_standalone_disclaimer() {
    let h = format!(
        r#"<title>{TITLE}</title><meta property="og:description" content="{START}"><article><p>Disclaimer: The views and investment tips expressed in this newspaper are those of the contributors.</p></article><script type="application/ld+json">{{"@type":"NewsArticle","headline":"{TITLE}","articleBody":"{START}"}}</script>"#
    );
    assert_eq!(parse_with_url(&h, URL, "en").text, START);
    assert!(
        !parse_with_url(&h.replacen(START, "Unrelated text", 1), URL, "en")
            .text
            .contains(START)
    );
}
#[test]
fn preserve_prices_after_a_corroborated_intro() {
    let h = format!(
        r#"<title>{TITLE}</title><article><p>{START}</p></article><script type="application/ld+json">{{"@type":"NewsArticle","headline":"{TITLE}","articleBody":"{START}&#xA;&#xA;{END} The opening price was 13.43 and it closed at 15.12."}}</script>"#
    );
    assert!(parse_with_url(&h, URL, "en").text.contains(END));
    assert!(!parse_with_url(
        &h.replace("\"headline\"", "\"isAccessibleForFree\":false,\"headline\""),
        URL,
        "en"
    )
    .text
    .contains(END));
}
#[test]
fn component_checks_the_decoded_body_for_restrictions() {
    for gate in [
        "<div class=paywall>",
        "<div class=subscriber-only>",
        "<meta itemprop=isAccessibleForFree content=false>",
    ] {
        let html = format!(
            r#"<title>{TITLE}</title><article-component :article='{{"title":"{TITLE}","status":1,"sponsored":0,"url":"{URL}","body":"{gate}<p>{START}</p><p>{END}</p>"}}'></article-component>"#
        );
        assert!(parse_with_url(&html, URL, "en").text.is_empty());
    }
}

#[test]
fn explicitly_free_body_requires_matching_page_and_public_description() {
    let html = format!(
        r#"<title>{TITLE}</title><meta property="og:description" content="{START}">
        <meta property="og:url" content="{URL}"><link rel="canonical" href="{URL}">
        <script type="application/ld+json">{{"@graph":[{{"@type":"NewsArticle","isAccessibleForFree":true,"mainEntityOfPage":"{URL}","description":"{START}","headline":"{TITLE}"}}]}}</script>
        <main><h1>{TITLE}</h1><article><p>{START}</p></article>
        <div id="articleFree" style="display: none;"><p>{END}</p><div>Other stories</div><p>There will be another public meeting next Tuesday, according to the chair.</p></div></main>"#
    );
    let text = parse_with_url(&html, URL, "en").text;
    assert!(
        text.starts_with(START) && text.contains(END) && !text.contains("Other stories"),
        "{text}"
    );
    let headed = html.replace("<h1>", "<header><h1>").replace("</h1>", "</h1><p class='art-img__caption'>The meeting was held at City Hall on Thursday.</p></header>");
    assert!(parse_with_url(&headed, URL, "en")
        .text
        .contains("City Hall"));
    for bad in [
        html.replace("true", "false"),
        html.replace(URL, "https://example.org/something-else"),
        html.replace("articleFree", "articleLock"),
        html.replace("<main>", "<main data-access='paid'>"),
        html.replace("<main>", "<main hidden>"),
        html.replace("<div id=", "<div aria-hidden='true' id="),
        html.replace("<div id=", "<div class='premium' id="),
        html.replace("true", r#"true,"hasPart":{"isAccessibleForFree":false}"#),
        html.replace("true", r#"true,"isLocked":true"#),
        html.replace("<article>", "<article class='locked'>"),
        html.replace("<article>", "<article class='subscriber-only'>"),
        html.replace("<div id=", "<div class='subscribers-only' id="),
        html.replace(
            "<main>",
            "<main><div class='paywall'>Subscribe to read</div>",
        ),
        html.replace("<article>", "<article class='members-only'>"),
        html.replace("<h1>", "<h1>Other "),
        html.replace("<h1>", "<h1 hidden>"),
        html.replace("<main>", "<main><div data-access='paid'></div>"),
        html.replace(
            "<main>",
            "<main><span itemprop='isAccessibleForFree' content='false'></span>",
        ),
        html.replace(
            "<main>",
            "<main><script type='APPLICATION/LD+JSON'>{}</script>",
        ),
        html.replace(
            "<main>",
            "<main><link rel='canonical' href='https://example.org/other'>",
        ),
        html.replace("<main>", "<main><div id='articleFree'></div>"),
    ] {
        assert!(!parse_with_url(&bad, URL, "en").text.contains(END));
    }
}

#[test]
fn generic_show_more_cannot_authorize_access_controlled_regions() {
    for id in ["articleLock", "articleFree"] {
        let html = format!(
            r#"<article><button onclick="document.getElementById('{id}').style.display='block';this.style.display='none'">Continue</button><div id="{id}" style="display: none;"><p>{START}</p><p>{END}</p></div></article>"#
        );
        assert!(!parse_with_url(&html, URL, "en").text.contains(END));
    }
}
