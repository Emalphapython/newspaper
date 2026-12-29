use emalpha_newspaper::parse;

const LEAD: &str = "The cooperative agreed to buy the entire harvest from local farms this year.";
const DETAIL: &str =
    "The purchase will guarantee growers a price of $240 per tonne for milling wheat.";
const END: &str = "The first shipments are due to reach the two regional mills in early October.";
const OFFER: &str = "Subscribe to receive these updates in your inbox every morning.";

fn page(label: &str, inside: &str) -> String {
    format!(
        r#"<meta property="og:type" content="article">
    <meta property="og:description" content="{LEAD}">
    <main><article><h1>New contract for growers</h1>
    <div class="{label}">{inside}<div class="ad-slot"><p>{OFFER}</p></div>
    <div><p>{DETAIL}</p><p>{END}</p></div></div>
    </article></main><div><p>{OFFER}</p></div>"#
    )
}

#[test]
fn an_ad_label_can_enclose_the_story_instead_of_a_single_ad() {
    for class in ["js-ad-section", "page_ads_zone"] {
        let html = page(class, &format!("<h2>{LEAD}</h2>"));
        let text = parse(&html, "en").text;
        assert!(text.contains(DETAIL) && text.contains(END), "{text}");
        assert_eq!(text, parse(&html.replace("ad-slot", "box"), "en").text);
        let slot = html.replace("class=\"ad-slot\"", "class=\"ad-slot\" data-ad-slot=\"4\"");
        let clean = parse(&slot, "en").text;
        assert!(clean.contains(DETAIL) && clean.contains(END) && !clean.contains(OFFER));
    }
}

#[test]
fn deeply_nested_copy_wins_over_the_donation_box() {
    let page = page("adn ads", &format!("<div><blockquote><p><span>“{LEAD}”</span></p></blockquote></div>"))
        .replace(&format!("content=\"{LEAD}\""), &format!("content=\"&quot;{LEAD}&quot;\""))
        .replace("</article>", &format!("<div><h3>Our appeal</h3><p>{OFFER}</p><p>Please consider donating a small amount to keep this newspaper running.</p></div></article>"));
    let text = parse(&page, "en").text;
    assert!(text.contains(DETAIL) && text.contains(END), "{text}");
}

#[test]
fn matching_words_alone_do_not_make_an_ad_a_story() {
    let base = page("ads", &format!("<p>{LEAD}</p>"));
    for partial in [
        base.replace("<p>The cooperative", "<p hidden>The cooperative"),
        base.replace(
            &format!("<p>{LEAD}</p>"),
            &format!("<template><p>{LEAD}</p></template>"),
        ),
    ] {
        let text = parse(&partial, "en").text;
        assert!(!text.contains(LEAD) && text.contains(DETAIL) && text.contains(END));
    }
    let stale = base.replacen(LEAD, "A different report about industrial machinery.", 1);
    assert_eq!(parse(&stale, "en").text, parse(&base, "en").text);
    for other in [
        base.replace("class=\"ads\"", "class=\"promo-ads\""),
        base.replace("<article>", "<article class='related'>"),
        base.replace("<article>", "<article data-access='paid'>"),
        base.replace("class=\"ads\"", "class=\"ads promo\""),
        base.replace("class=\"ads\"", "class=\"ads\" data-ad-slot=\"4\""),
        base.replace("class=\"ads\"", "class=\"ads\" hidden"),
        base.replace("class=\"ads\"", "class=\"ads\" aria-hidden=\"true\""),
        base.replace("<article>", "<aside>").replace("</article>", "</aside>"),
        base.replace("<article>", r#"<script type="application/ld+json">{"@type":"NewsArticle","isAccessibleForFree":false}</script><article>"#),
    ] {
        let text = parse(&other, "en").text;
        assert!(!text.contains(DETAIL), "{other} {text}");
    }
}
