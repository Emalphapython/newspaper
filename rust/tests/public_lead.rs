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

#[test]
fn visible_lead_under_headline_beats_a_hidden_subscription_offer() {
    use emalpha_newspaper::parse_with_url;
    let url = "https://news.example/transport";
    let html = format!(
        r#"<title>Bridge reopens</title><meta name="description" content="{LEAD}">
        <script type="application/ld+json">{{"@type":"Article","mainEntityOfPage":{{"@id":"{url}"}},"headline":"Bridge reopens","description":"{LEAD}","isAccessibleForFree":false}}</script>
        <div class="menu-content"><main><div><h1>Bridge reopens</h1><p class="lead">{LEAD}</p></div>
        <section class="paywall"><div class="hidden paywall-content-fallback">
        <ul><li>{PROMPT}</li><li>Subscribe to our service and receive unlimited access to all archives and digital tools.</li></ul>
        </div></section></main></div>
        <div class="hidden"><section class="paywall"><div class="hidden paywall-content-fallback">
        <ul><li>{PROMPT}</li><li>Subscribe to our service and receive unlimited access to all archives and digital tools.</li></ul>
        </div></section></div>"#
    );
    assert_eq!(parse_with_url(&html, url, "en").text, LEAD);
    for bad in [
        html.replace("<p class=\"lead\">", "<p class='lead' hidden>"),
        html.replace(
            "<p class=\"lead\">",
            "<p class='lead' data-access='private'>",
        ),
        html.replace("<main>", "<main aria-hidden='true'>"),
        html.replace("<main>", "<main class='subscriber-only'>"),
        html.replace("<main>", "<main data-status='draft'>"),
        html.replace("<main>", "<main data-visibility='hidden'>"),
        html.replace("<main>", "<main class='fade-text'>"),
        html.replace("class=\"lead\"", "class='lead fade-text'"),
        html.replace("<main>", "<main data-deleted='true'>"),
        html.replace("<main>", "<main role='link'>"),
        html.replace(
            "\"@type\":\"Article\"",
            "\"@type\":\"Article\",\"isDeleted\":true",
        ),
        html.replacen(LEAD, "A different description", 1),
        html.replace("<h1>Bridge", "<h1>Road"),
        html.replace(url, "https://news.example/other"),
        html.replace(&format!(r#"<p class="lead">{LEAD}</p>"#), ""),
    ] {
        assert!(parse_with_url(&bad, url, "en").text.is_empty(), "{bad}");
    }
}

#[test]
fn faded_restricted_copy_and_signup_benefits_do_not_count_as_a_story() {
    let html = format!(
        r#"<title>New routes</title><meta property="og:description" content="The authorities plan to expand the existing railway to ...">
        <script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":false,"hasPart":{{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".copy"}}}}</script>
        <article><h1>New routes</h1><div class="copy limited_summary">
          The authorities plan to expand the existing railway to the capital.<div class="summary_fader"></div>
        </div><section id="story_sign_up"><p>{PROMPT}</p>
        <ul><li>Corporate research and the latest market prices.</li><li>All our printed and electronic editions and digital tools.</li></ul>
        <button>Register</button></section></article>"#
    );
    for bad in [html.clone(), html.replace("<section ", "<section hidden ")] {
        assert!(parse(&bad, "en").text.is_empty(), "{bad}");
    }
    let with_lead = html.replace("</h1>", &format!("</h1><p>{LEAD}</p>"));
    assert_eq!(parse(&with_lead, "en").text, LEAD);
    // The offer or the restricted continuation can repeat the public lead.
    // A substring match must never erase that corroborated public paragraph.
    for repeated in [
        with_lead.replace(PROMPT, LEAD),
        with_lead.replace(
            "The authorities plan to expand the existing railway to the capital.",
            LEAD,
        ),
        with_lead.replace(
            PROMPT,
            &format!("Read more reports like this. {LEAD} Join now."),
        ),
        with_lead.replace(
            "The authorities plan",
            &format!("Background. {LEAD} The authorities plan"),
        ),
    ] {
        assert_eq!(parse(&repeated, "en").text, LEAD);
    }
    let report =
        format!("<article><h1>Other routes</h1><p>{LEAD}</p><p>{LEAD}</p><p>{LEAD}</p></article>");
    assert!(parse(&format!("{report}{html}"), "en").text.contains(LEAD));
}
