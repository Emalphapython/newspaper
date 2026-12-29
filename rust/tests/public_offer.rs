use emalpha_newspaper::parse_with_url;

const LINK: &str = "https://example.com/markets";
const HEAD: &str = "Timber shipments gained eight percent in the third quarter";
const DECK: &str = "The average cost per shipment fell by five percent despite higher exports.";
const LEAD: &str =
    "The most recent customs figures show a change in demand from furniture manufacturers.";
const PROMPT: &str = "Select your membership plan to read the remainder of the report.";
const OTHER: &str =
    "Unexpected losses at the holding company have delayed the next round of capital investment.";
const PAID: &str =
    "The full breakdown of the twenty largest importers is available in the subscriber appendix.";

fn newsletter() -> String {
    format!(
        r#"<title>{HEAD}</title>
    <meta property="og:type" content="article"><meta property="og:title" content="{HEAD}">
    <meta property="og:description" content="{DECK}"><meta property="og:url" content="{LINK}/">
    <link rel="canonical" href="{LINK}/">
    <script type="application/ld+json">{{"@type":"NewsArticle","url":"{LINK}/","headline":"{HEAD}",
    "mainEntityOfPage":{{"@type":"WebPage","@id":"{LINK}/"}},"isAccessibleForFree":false,
    "hasPart":[{{"@type":"WebPageElement","cssSelector":".opening, .snippet","isAccessibleForFree":true}},
               {{"@type":"WebPageElement","cssSelector":".restricted","isAccessibleForFree":false}}]}}</script>
    <article><header><h1>{HEAD}</h1><div class="opening" itemprop="description">{DECK}</div></header>
    <div class="article-body">
     <div class="tease"><div class="snippet"><p>{LEAD}</p></div></div>
     <div class="reader-paywall" data-nosnippet>
       <h2>{PROMPT}</h2>
       <p>Members receive unlimited access to the latest reports and all earlier research in the archive.</p>
       <p>You can end your subscription quickly and easily at any time.</p>
       <ul><li>All the market briefings prepared each day by our analysts</li>
           <li>Flexible access for every colleague on your investment team</li></ul>
       <a href="/offers">See the plans</a><a href="/login">Sign in</a>
     </div>
     <div class="restricted" hidden><p>{PAID}</p></div>
    </div></article>"#
    )
}

fn text(html: &str, url: &str) -> String {
    parse_with_url(html, url, "en").text
}

#[test]
fn public_deck_and_opening_outrank_a_subscription_offer() {
    for url in [LINK, &format!("{LINK}/")] {
        for page in [
            newsletter(),
            newsletter().replace("<h1>", "<h1 data-link='/markets/'>"),
            newsletter()
                .replace("reader-paywall", "user-paywall")
                .replace(".opening, .snippet", ".opening,.snippet")
                .replace(PROMPT, "Accès réservé aux abonnés pour la suite du rapport"),
        ] {
            assert_eq!(text(&page, url), format!("{DECK}\n\n{LEAD}"));
        }
    }
}

#[test]
fn a_longer_report_cannot_be_replaced_by_a_short_deck() {
    let page = newsletter().replace(
        "<div class=\"article-body\">",
        &format!("<div class=\"article-body\"><p>{OTHER}</p><p>{OTHER}</p>"),
    );
    assert!(text(&page, LINK).contains(OTHER));
}

#[test]
fn genuine_reports_with_links_are_not_subscription_menus() {
    let story = newsletter()
        .replace(PROMPT, "Manufacturers cut investment plans amid new market risks")
        .replace("Members receive unlimited access to the latest reports and all earlier research in the archive.",OTHER)
        .replace("You can end your subscription quickly and easily at any time.", "Their suppliers agreed to review the terms of the contract at the end of March.")
        .replace("See the plans", "Source")
        .replace("Sign in","Annual report");
    for page in [
        story.replace("reader-paywall", "no-paywall"),
        story.replace("reader-paywall", "non-paywall"),
        story.replace("data-nosnippet", "itemprop='articleBody' data-nosnippet"),
        story.replace("data-nosnippet", ""),
        story.replace("reader-paywall", "statistics"),
    ] {
        let body = text(&page, LINK);
        assert!(body.contains(OTHER), "{body}");
    }
}

#[test]
fn only_a_matching_headline_permalink_may_repeat_the_canonical_path() {
    let page = newsletter();
    for changed in [
        page.replace("<h1>", "<h1 data-link='/different'>"),
        page.replace("<h1>", "<h1 data-link='//markets/'>"),
        page.replace("<h1>", "<h1 data-link='/markets/' onclick='next()'>"),
        page.replace("<h1>", "<h1 data-link='/markets/'>")
            .replace("<title>", "<base href='https://other.example/'><title>"),
        page.replace("<h1>", "<h1 data-link='/markets/?tx=1'>"),
        page.replace("<header>", "<header data-link='/markets/'>"),
        page.replace(
            "<header>",
            "<header><link rel='canonical' href='/different'>",
        ),
        page.replace(
            "<header>",
            "<header><meta property='og:url' content='https://example.com/unrelated'>",
        ),
    ] {
        let body = text(&changed, LINK);
        assert!(
            !body.contains(PAID) && !body.contains(LEAD) && !body.contains(DECK),
            "{body}"
        );
    }
}

#[test]
fn ambiguous_selectors_and_different_addresses_never_authorize_a_replacement() {
    let page = newsletter();
    for changed in [
        page.replace(".opening, .snippet", ".opening, .snippet, .restricted"),
        page.replace(".opening, .snippet", ".opening, .snippet, "),
        page.replace(".opening, .snippet", ".opening, .snippet.more"),
        page.replace(".opening, .snippet", ".opening, div > .snippet"),
        page.replace(".opening, .snippet", ".opening, .snippet, .opening"),
        page.replace(
            &format!("\"url\":\"{LINK}/\""),
            "\"url\":\"https://example.com/other\"",
        ),
        page.replace(
            &format!("\"@id\":\"{LINK}/\""),
            "\"@id\":\"https://example.com/other\"",
        ),
        page.replace("<header>", "<header data-story-url='/other'>"),
    ] {
        let body = text(&changed, LINK);
        assert!(!body.contains(PAID) && !body.contains(LEAD) && !body.contains(DECK));
    }
    for other in [
        "https://example.com/other",
        "https://example.com/markets?v=1",
    ] {
        let body = text(&page, other);
        assert!(!body.contains(PAID) && !body.contains(LEAD) && !body.contains(DECK));
    }
}

#[test]
fn do_not_copy_hidden_or_unrelated_text_into_a_public_excerpt() {
    let page = newsletter();
    for marker in [
        "hidden",
        "aria-hidden='true'",
        "data-status='draft'",
        "data-visibility='private'",
        "data-sponsored='true'",
        "data-story-url='/other'",
        "data-ad-slot='tower'",
    ] {
        let replaced = page.replace(
            "itemprop=\"description\"",
            &format!("itemprop=\"description\" {marker}"),
        );
        let body = text(&replaced, LINK);
        assert_eq!(body, LEAD, "{marker}");
    }
}

#[test]
fn metadata_can_confirm_a_visible_sentence_but_cannot_supply_it() {
    let page = newsletter();
    for changed in [
        page.replace(&format!(">{DECK}</div>"), &format!(">{OTHER}</div>")),
        page.replace(&format!(">{DECK}</div>"), "></div>"),
        page.replace("class=\"opening\"", "class=\"opening restricted\""),
        page.replace("class=\"opening\"", "class=\"another-deck\""),
        page.replace("itemprop=\"description\"", "data-name=\"description\""),
    ] {
        assert_eq!(text(&changed, LINK), LEAD);
    }
    let no_intro = page.replace("class=\"snippet\"", "class=\"snippet restricted\"");
    assert_eq!(text(&no_intro, LINK), DECK);
}
