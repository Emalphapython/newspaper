use emalpha_newspaper::parse;

const INTRO: &str =
    "The finance ministry is preparing to publish the new employment figures this Friday.";
#[test]
fn page_loading_style_does_not_hide_the_whole_document() {
    let page = format!("<body style='visibility:hidden'><article><p>{INTRO}</p></article></body>");
    assert_eq!(parse(&page, "en").text, INTRO);
    assert!(
        parse(&page.replace("visibility:hidden", "display:none"), "en")
            .text
            .is_empty()
    );
}

fn loading_page(title: &str, opening: &str, follow: &str) -> String {
    format!(
        "<meta property='og:title' content='{title}'><meta name='description' content='{opening}'>
         <body><div style='visibility:hidden'>
         <div><a href='/'>Home</a><a href='/economy'>Economy</a><a href='/reports'>Reports</a></div>
         <div><h1>{title}</h1><div><p><strong>{opening}</strong></p>{follow}</div></div>
         </div></body>"
    )
}

#[test]
fn a_mask_over_navigation_and_a_corroborated_story_is_a_loading_layout() {
    let title = "進口需求與重建計畫";
    let opening = "研究機構公布的最新統計顯示，隨著住宅修繕工程在北部各地展開，當地五金設備的進口需求已經連續三個月維持穩定。";
    let follow = "今年上半年進口金額較去年同期成長百分之九，主要來自中小型建築公司的採購。";
    let page = loading_page(title, opening, &format!("<p>{follow}</p>"));
    assert_eq!(parse(&page, "zh").text, format!("{opening}\n\n{follow}"));
    let page = loading_page("Employment figures", INTRO, "");
    assert_eq!(parse(&page, "en").text, INTRO);
}

#[test]
fn a_mask_does_not_unhide_a_story_section_or_a_different_page() {
    let page = loading_page("Employment figures", INTRO, "");
    for changed in [
        page.replace("visibility:hidden", "display:none"),
        page.replace("<div style", "<div aria-hidden='true' style"),
        page.replace("<div style", "<div data-private='true' style"),
        page.replace("<div style", "<div data-access='paid' style"),
        page.replace("content='Employment", "content='Foreign"),
        page.replace(&format!("content='{INTRO}'"), "content='Something else'"),
        page.replace("<a href=", "<span data-href=")
            .replace("</a>", "</span>"),
        page.replace("<body>", "<body><h1>Another report</h1>"),
        page.replace(
            "<body>",
            "<body><p>Another story already visible on the page.</p>",
        ),
    ] {
        assert!(!parse(&changed, "en").text.contains(INTRO), "{changed}");
    }
    for flag in [
        "hidden",
        "style='visibility:hidden'",
        "aria-hidden='true'",
        "class='paywall'",
    ] {
        let more = format!("<div {flag}><p>The concealed jobs report has been sent to a different audience today.</p></div>");
        assert_eq!(
            parse(&loading_page("Employment figures", INTRO, &more), "en").text,
            INTRO,
            "{flag}"
        );
    }
}

#[test]
fn loading_layout_does_not_override_identity_or_explicit_access() {
    let page = loading_page("Employment figures", INTRO, "");
    for conflict in [
        "<title>Football club hires coach</title>",
        "<meta name='visibility' content='private'>",
        "<script type='application/ld+json'>{\"@type\":\"NewsArticle\",\"isDeleted\":true}</script>",
        "<script type='application/ld+json'>{\"requiresLogin\":true}</script>",
    ] {
        let changed = page.replace("<body>", &format!("{conflict}<body>"));
        assert!(parse(&changed, "en").text.is_empty(), "{conflict}");
    }
    for changed in [
        page.replace("Employment figures", ""),
        page.replace("href='/", "href='#"),
        page.replace("/reports", "/").replace("/economy", "/"),
        page.replace("<h1>", "<h1><a href='/other'>")
            .replace("</h1>", "</a></h1>"),
        page.replace("<div style", "<div role='dialog' style"),
        page.replace("<div style", "<div data-visibility='private' style"),
        page.replace("<h1>", "<article><h1>")
            .replace("</h1>", "</h1></article><article><h2>Another report</h2>"),
    ] {
        assert!(!parse(&changed, "en").text.contains(INTRO), "{changed}");
    }
    for flag in [
        "data-private='true'",
        "style='content-visibility:hidden'",
        "data-login-required='true'",
    ] {
        let more = format!(
            "<p {flag}>The second payroll report has not been approved for publication.</p>"
        );
        assert_eq!(
            parse(&loading_page("Employment figures", INTRO, &more), "en").text,
            INTRO
        );
    }
}
#[test]
fn a_loading_page_needs_visible_navigation_and_reported_facts() {
    let page = loading_page("Employment figures", INTRO, "");
    for news in [
        page.replace("<a href", "<a hidden href"),
        page.replace("<div><a", "<template><a").replace("</a></div>", "</a></template>"),
        page.replace("<div><a", "<div class='hidden'><a"),
        page.replace("/economy", "/#one").replace("/reports", "/#two"),
        page.replace("<body>", "<meta name='visibility' content='private'><meta name='visibility' content='private'><body>"),
    ] {
        assert!(parse(&news, "en").text.is_empty(), "{news}");
    }
    for notice in [
        "Sign up for our daily newsletter and get financial news delivered to your inbox every morning.",
        "Subscribe today and enjoy unlimited access to our award-winning journalism for one dollar a month.",
        "Please enable JavaScript to continue reading the news in your browser.",
        "We use cookies to improve your experience and to provide you with personalized content.",
    ] {
        assert!(parse(&loading_page("Employment figures", notice, ""), "en").text.is_empty(), "{notice}");
    }
}

#[test]
fn keep_public_intro_instead_of_hidden_continuation_or_copy_dialog() {
    let page=format!("<main><div class='story-contents'><p id='first-element'>{INTRO}</p><div class='paywall' style='display:block;visibility:hidden'><p>The hidden unemployment rate is now over 5 percent.</p></div></div><div class='copy-blocker'><div class='copy-blocker__modal'><p>Please share this link rather than copying the story from our website. For information and access, contact our newsroom during business hours.</p></div></div></main>");
    assert_eq!(parse(&page, "en").text, INTRO);
}
#[test]
fn whole_layout_mask_is_distinct_from_a_hidden_story_section() {
    for page in [
        format!("<table><tr><td class='layout-content'><div id='content' class='content' style='visibility:hidden'><div class='article-top'>Report</div><div class='article-content'><p>{INTRO}</p></div><div class='article-comments'></div></div></td></tr></table>"),
        format!("<main><div class='themify_builder_content tb_generate_css' style='visibility:hidden;opacity:0'><div class='module_row'><h1>Employment figures</h1></div><div class='module_row'><p>{INTRO}</p></div></div></main>"),
    ] {
        assert_eq!(parse(&page,"en").text, INTRO);
        for hidden in [page.replace("visibility:hidden", "display:none"), page.replace("style=", "hidden style="),page.replace("style=", "aria-hidden='true' style="),page.replace("style=", "data-access='premium' style=")] {
            assert!(parse(&hidden,"en").text.is_empty());
        }
    }
}
#[test]
fn recommendation_card_in_a_subscription_offer_is_not_the_report() {
    let other="The central bank has released new figures on payments to households and how many families will benefit from the proposed change in the law.";
    let page=format!("<title>Housing and regional development</title><article><div class='wall paywall'><section><article><p class='p2-teaser'>{other}</p></article></section></div></article>");
    assert!(parse(&page, "en").text.is_empty());
    let preview = page.replace("<div class=", &format!("<p>{INTRO}</p><div class="));
    assert_eq!(parse(&preview, "en").text, INTRO);
    assert_eq!(
        parse(&page.replace("wall paywall", "editorial"), "en").text,
        other
    );
}
#[test]
fn duplicate_subscription_prices_must_not_stop_empty_body_retry() {
    let price = "Get our full reporting on the city's finances for only $2.99 for the first year.";
    let page = format!("<title>Regional economy</title><article><div class='wall paywall'><h3 class='paywall__label desktop'>{price}</h3><h3 class='paywall__label mobile'>{price}</h3></div></article>");
    let text = parse(&page, "en").text;
    assert!(text.is_empty(), "{text}");
}

#[test]
fn project_panels_between_story_and_comments() {
    let html=format!("<table><tr><td class='layout-content'><div id='content' style='visibility:hidden'><div class='article-top'>Report</div><div class='article-content'><p>{INTRO}</p></div><div class='article-projects'></div><div class='section-header'></div><div class='articles'></div><div class='article-comments'></div></div></td></tr></table>");
    assert_eq!(parse(&html, "en").text, INTRO);
    assert!(
        parse(&html.replace("visibility:hidden", "display:none"), "en")
            .text
            .is_empty()
    );
}
