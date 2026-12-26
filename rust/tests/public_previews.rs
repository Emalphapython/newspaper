use emalpha_newspaper::parse;

const LEAD: &str =
    "The new project will help residents in the community make payments at the local branch.";
const PITCH: &str = "Members of our club have access to a range of features including courses, special events and early access.";

#[test]
fn prefer_visible_preview_to_matching_subscription_offer() {
    let page = format!(
        r#"<main><h1>Banking news</h1><article data-paid="true"><div class="news-paywall-preview"><p>{LEAD}</p></div><div class="news-paywall-wrap"><p>{PITCH}</p><p>{PITCH}</p></div></article></main>"#
    );
    assert_eq!(parse(&page, "en").text, LEAD);
    for attr in ["hidden", "aria-hidden='true'", "style='display:none'"] {
        assert!(!parse(
            &page.replace(
                "class=\"news-paywall-preview",
                &format!("{attr} class=\"news-paywall-preview")
            ),
            "en"
        )
        .text
        .contains(LEAD));
    }
}

#[test]
fn skip_detached_disclosure_card_for_locked_story() {
    let page = format!(
        r#"<main><h1>Banking news</h1><meta itemprop="isAccessibleForFree" content="false"><article><div class="paywalled-content no-paywall" itemprop="articleBody"><p>Private</p></div></article><div><h4 id="disclosure-title_box">{PITCH}</h4><p>{PITCH}</p><a href="/offers">Offer</a></div></main>"#
    );
    assert_eq!(parse(&page, "en").text, "");
    assert!(parse(&page.replace("false", "true"), "en")
        .text
        .contains(PITCH));
}
#[test]
fn metadata_confirmed_summary_in_caption_layout() {
    let page = format!(
        r#"<script type="application/ld+json">{{"isAccessibleForFree":false,"hasPart":{{"cssSelector":".paywall"}}}}</script><meta property="og:description" content="{LEAD}"><div class="c-detail head-and-caption"><div class="c-detail-head"><h1>Banking news</h1></div><div class="c-detail-body"><div class="summary"><p>{LEAD}</p></div><div hidden>Private story</div></div></div>"#
    );
    assert_eq!(parse(&page, "en").text, LEAD);
    assert_eq!(
        parse(&page.replacen(LEAD, "Another article", 1), "en").text,
        ""
    );
    assert_eq!(
        parse(&page.replace("<div class", "<div hidden class"), "en").text,
        ""
    );
}

#[test]
fn disclosure_link_cannot_discard_its_parent_story() {
    let page = r#"<main><h1>Markets Today</h1><meta itemprop="isAccessibleForFree" content="true"><article><p>The investment committee published its review of activity across the markets.</p><p>The institute expects this trend to continue throughout the coming year.</p><div class="paywalled-content" hidden></div><h4 id="disclosure-title_box">Disclosure</h4><a href="/disclosure">Legal</a></article></main>"#;
    let expected = "The investment committee published its review of activity across the markets.\n\nThe institute expects this trend to continue throughout the coming year.";
    assert_eq!(parse(page, "en").text, expected);
    assert_eq!(parse(&page.replace("true", "false"), "en").text, expected);
}

#[test]
fn disclosure_cannot_discard_a_nested_article() {
    let page = format!(
        r#"<main><meta itemprop="isAccessibleForFree" content="false"><div class="paywalled-content" hidden></div><div><h4 id="disclosure-title_box">Disclosure</h4><article><p>{LEAD}</p><p>{PITCH}</p></article><a href="/disclosure">Legal</a></div></main>"#
    );
    let text = parse(&page, "en").text;
    assert!(text.contains(LEAD) && text.contains(PITCH), "{text}");
}

#[test]
fn document_subscription_flag_does_not_discard_public_lead() {
    let page=format!("<html data-paywall='true'><body><article><p>{LEAD}</p><div data-paid='true'><p>{PITCH}</p></div></article></body></html>");
    assert_eq!(parse(&page, "en").text, LEAD);
}

#[test]
fn free_newsletter_must_own_the_visible_template() {
    let page = format!("<main><article class='hentry category-free-newsletter'><h1>Public budget</h1><div class='entry-content paid-content'><p>{LEAD}</p><p>{PITCH}</p></div></article></main>");
    assert_eq!(parse(&page, "en").text, format!("{LEAD}\n\n{PITCH}"));
    for blocked in [
        page.replace("category-free-newsletter", "category-newsletter"),
        page.replace("<article", "<article data-access='premium'"),
        page.replace("<div", "<div hidden"),
        page.replace("<div", "<div data-ad-slot='sponsor'"),
        page.replace("<div", "<div data-paid='true'"),
        page.replace("<div", "<div data-access='restricted'"),
        page.replace("<div", "<section><div")
            .replace("</div>", "</div></section>"),
    ] {
        assert!(!parse(&blocked, "en").text.contains(LEAD), "{blocked}");
    }
}

#[test]
fn newsletter_only_licenses_its_own_unmarked_editorial_blocks() {
    let offer = "<hr><p class='wp-block-paragraph'>Subscribe today for <a href='/subscriptions/'>unlimited access</a> at $25 a month.</p><hr>";
    let page = format!("<main><article class='hentry category-free-newsletter'><div class='entry-content paid-content'><p>{LEAD}</p>{offer}<p>{PITCH}</p></div></article></main>");
    assert_eq!(parse(&page, "en").text, format!("{LEAD}\n\n{PITCH}"));
    for attr in [
        "inert",
        "data-paid",
        "data-paid=' true '",
        "data-paywall-wrapper='true'",
        "aria-hidden='true'",
    ] {
        assert!(
            !parse(&page.replace("<div ", &format!("<div {attr} ")), "en")
                .text
                .contains(LEAD),
            "{attr}"
        );
    }
    for class in ["premium-content", "paywall", "subscriber-only", "sponsored"] {
        assert!(
            !parse(
                &page.replace("entry-content", &format!("{class} entry-content")),
                "en"
            )
            .text
            .contains(LEAD),
            "{class}"
        );
    }
    for wrapper in ["aside", "section class='recommendations'"] {
        let wrapped = page.replace("<article", &format!("<{wrapper}><article"));
        assert!(!parse(&wrapped, "en").text.contains(LEAD));
    }
}
