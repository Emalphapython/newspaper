use emalpha_newspaper::parse;

const LEAD: &str =
    "The city plans to reopen the bridge on Monday after a year of repairs to the deck.";
const PROMPT: &str =
    "You can subscribe today to read the rest of this article and all our other reports.";

#[test]
fn published_lead_beats_adjacent_subscription_notice() {
    let html = format!(
        r#"<meta property="og:description" content="{LEAD}">
        <div class="non-paywall transparent-text">{LEAD}</div>
        <div class="subscription-disclaimer"><p>{PROMPT}</p><p>{PROMPT}</p></div>"#
    );
    assert_eq!(parse(&html, "en").text, LEAD);
    let complete = format!("{html}<article><p>{LEAD}</p><p>The first crossing will be made by city buses on the newly repaired deck.</p></article>");
    assert!(parse(&complete, "en").text.contains("city buses"));
    for attr in ["hidden", "data-access=paid", "class=paywall"] {
        let bad = html
            .replace(
                "<div class=\"non-paywall transparent-text\">",
                &format!("<section {attr}><div class=\"non-paywall transparent-text\">"),
            )
            .replace("</div>\n", "</div></section>\n");
        assert!(!parse(&bad, "en").text.contains(LEAD));
    }
}

#[test]
fn clipped_article_before_nosnippet_notice() {
    let html = format!(
        r#"<meta property="og:description" content="{LEAD}... | Website">
        <div><div><p>{LEAD} The work cost three million...</p></div></div>
        <div data-nosnippet="true"><div><p>{PROMPT}</p><p>{PROMPT}</p></div></div>"#
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{LEAD} The work cost three million...")
    );
}

#[test]
fn noscript_deck_needs_matching_headline_and_description() {
    let html = format!(
        r#"<title>Bridge reopens</title><meta property="og:description" content="{LEAD}">
        <body><noscript><div><h1>Bridge reopens</h1><p>{LEAD}</p></div></noscript>"#
    );
    assert_eq!(parse(&html, "en").text, LEAD);
    for bad in [
        html.replace("<h1>Bridge", "<h1>Road"),
        html.replace("<h1>Bridge", "<h1><span hidden>Bridge</span>"),
        html.replace("<h1>Bridge", "<h1><span class='paywall'>Bridge</span>"),
        html.replace("<p>", "<p hidden>"),
        html.replacen(LEAD, "Another story", 1),
    ] {
        assert!(parse(&bad, "en").text.is_empty());
    }
}

#[test]
fn headline_and_brief_outrank_a_footer_profile() {
    let brief = "12月17日，日经225指数高开0.85%，报58525.82点。韩国综指高开3.03%，报5192.30点。";
    let html = format!(
        r#"<title>日韩股市集体高开</title><meta property="og:description" content="{brief}">
    <div><h1>日韩股市集体高开</h1><div><time>2026-12-17</time></div>
    <div class="articleWrap">{brief}</div></div>
    <div class="footIntro">本平台是一家以财经报道为核心的全媒体服务机构，于2017年12月16日上线，主要提供金融市场分析、最新行业信息和投资者教育服务。我们致力于提供准确、全面和及时的市场资讯，为读者带来更深入的财经报道。</div>"#
    );
    assert_eq!(parse(&html, "zh").text, brief);
    for bad in [
        html.replace("<h1>", "<h1 hidden>"),
        html.replace("class=\"articleWrap\"", "hidden class=\"articleWrap\""),
        html.replace("articleWrap", "articleWrap paywall"),
        html.replacen(brief, "Another story", 1),
    ] {
        assert_ne!(parse(&bad, "zh").text, brief);
    }
}

#[test]
fn clipped_block_precedes_member_login() {
    let html = format!(
        r#"<meta property="og:description" content="{LEAD}...">
    <div id="entry"><div class="block">{LEAD} Repairs cost three million...</div>
    <div><p>{PROMPT}</p><p>{PROMPT}</p><a href="/account/login/">Login</a></div></div>"#
    );
    let lead = format!("{LEAD} Repairs cost three million...");
    assert_eq!(parse(&html, "en").text, lead);
    for bad in [
        html.replace("class=\"block\"", "hidden"),
        html.replacen(LEAD, "Other story", 1),
        html.replace("/login/", "/other/"),
    ] {
        assert_ne!(parse(&bad, "en").text, lead);
    }
}

#[test]
fn inert_blurred_paywall_cannot_supply_body_or_caption() {
    let placeholder="Lorem ipsum dolor sit amet, consetetur sadipscing elitr, sed diam nonumy eirmod tempor invidunt ut labore et dolore magna aliquyam erat.";
    let html = format!(
        r#"<meta property="og:description" content="{LEAD}">
    <article><div inert class="--blurredContent paywall__paywallGridElement" data-testid="paywall-blurred-content"><figure>{LEAD}</figure><p>{placeholder}</p><p>{placeholder}</p></div></article>"#
    );
    assert_eq!(parse(&html, "de").text, "");
    assert_eq!(
        parse(
            &html.replace("<article>", &format!("<article><p>{LEAD}</p>")),
            "en"
        )
        .text,
        LEAD
    );
}
