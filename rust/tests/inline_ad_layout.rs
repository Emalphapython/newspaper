use emalpha_newspaper::parse;

const LEAD: &str =
    "県内の小学校では新学期の開始に向けて準備が進み、教育委員会は新しい通学路を発表しました。";
const DETAIL: &str =
    "通学路には安全対策として横断歩道が設置され、新学期から警備員が配置される予定です。";
const AD: &str = "この商品の購入者には特別な割引があります。今すぐお申し込みください。";

fn page(class: &str, summary: &str) -> String {
    format!("<meta property='og:description' content='{summary}'><main><article><h1>新しい通学路</h1><section class='{class}'><div><p><span>{LEAD}</span></p></div><div class='ad'><p>{AD}</p></div><h2>安全対策</h2><p>{DETAIL}</p></section></article></main>")
}

fn story_layout(base: &str, region: &str) -> String {
    format!(
        "<meta property='og:type' content='article'>
         <meta property='og:title' content='新しい通学路'>
         <section class='{base} {base}--ads-{region}'>
         <div class='grid {base}__wrapper'><main class='{base}__main'>
         <header><h1>来年の春から小学校の通学路が変わります</h1></header>
         <article class='{base}__content'><p>{LEAD}</p>
         <div class='ad-slot'><p>{AD}</p></div><p>{DETAIL}</p></article>
         </main><aside><p>{AD}</p></aside></div></section><section><h2>関連記事</h2></section>"
    )
}

#[test]
fn a_regional_ad_setting_does_not_hide_the_main_article() {
    for (base, region) in [("daily", "east"), ("news-room", "pt"), ("report", "jp")] {
        let layout = story_layout(base, region);
        let story = parse(&layout, "ja");
        assert!(story.text.starts_with(LEAD) && story.text.ends_with(DETAIL));
        assert_eq!(
            story.text,
            parse(&layout.replace("ad-slot", "box"), "ja").text
        );
        let slot = layout.replace("class='ad-slot'", "class='ad-slot' data-ad-slot='inline'");
        assert_eq!(parse(&slot, "ja").text, format!("{LEAD}\n\n{DETAIL}"));
    }
}

#[test]
fn a_placement_modifier_never_cancels_an_independent_ad_or_visibility_signal() {
    let layout = story_layout("daily", "east");
    for variant in [
        layout.replace("--ads-east", "--ads-east ad"),
        layout.replace("--ads-east", "--ads-sponsored"),
        layout.replace("daily daily--", "slot daily--"),
        layout.replace("daily__content", "other__content"),
        layout.replace("<h1>", "<h1 hidden>"),
    ] {
        let story = parse(&variant, "ja");
        assert!(story.text.starts_with(LEAD) && story.text.ends_with(DETAIL));
        assert!(!story.text.contains("来年の春"));
    }
    for bad in [
        layout.replace("--ads-east", "--ads-east promo"),
        layout.replace("<article ", "<article hidden "),
        layout.replace("<section class", "<section hidden class"),
        layout.replace("<main ", "<main data-sponsored='true' "),
        layout.replace("<section class", "<section data-ad-slot='top' class"),
    ] {
        assert!(!parse(&bad, "ja").text.contains(LEAD), "{bad}");
    }
}

#[test]
fn placement_scope_keeps_the_story_but_not_nested_ads() {
    for class in ["article_inline_ad_target", "story-inline-ad-target"] {
        let text = parse(&page(class, LEAD), "ja").text;
        assert!(text.contains(LEAD) && text.contains(DETAIL), "{text}");
        let slot = page(class, LEAD).replace("class='ad'", "data-ad-slot='column' class='ad'");
        let clean = parse(&slot, "ja").text;
        assert!(clean.contains(LEAD) && clean.contains(DETAIL) && !clean.contains(AD));
    }
}

#[test]
fn a_stale_description_or_layout_modifier_does_not_hide_visible_prose() {
    for (class, summary) in [
        ("article_inline_ad_target", AD),
        ("inline_ad_placement", LEAD),
        ("article_inline_ad_target ad", LEAD),
    ] {
        let html = page(class, summary);
        let story = parse(&html, "ja").text;
        assert!(story.starts_with(LEAD) && story.ends_with(DETAIL));
        for flag in ["hidden", "data-ad-slot='rail'", "data-paid='true'"] {
            assert!(!parse(
                &html.replace("<section ", &format!("<section {flag} ")),
                "ja"
            )
            .text
            .contains(DETAIL));
        }
    }
    assert!(!parse(&page("article_inline_ad_target promo", LEAD), "ja")
        .text
        .contains(DETAIL));
}

#[test]
fn a_center_column_between_ad_slots_keeps_its_reporting() {
    let page = format!(
        "<article><div class='press-pre-ad-layout press-post-article-grid'>
        <aside class='press-after-ad-left'><p>{AD}</p></aside>
        <div class='press-pre-ad-center'><div class='press-article-inner'>
          <div class='press-article-body'><p>{LEAD}</p>
          <div class='ad'><p>{AD}</p></div><p>{DETAIL}</p></div>
        </div></div>
        <div class='press-side-ad'><p>{AD}</p></div>
        </div></article>"
    );
    let text = parse(&page, "ja").text;
    assert!(text.contains(LEAD) && text.contains(DETAIL), "{text}");
    let slot = page
        .replace("class='ad'", "class='ad' data-ad-slot='inline'")
        .replace(
            "class='press-side-ad'",
            "class='press-side-ad' data-ad-slot='side'",
        );
    assert_eq!(parse(&slot, "ja").text, format!("{LEAD}\n\n{DETAIL}"));
    for variant in [
        page.replace("press-pre-ad-layout", "press-pre-ad-layout ad"),
        page.replace("press-article-body", "press-ad-body"),
        page.replace("press-post-article-grid", "press-banner-grid"),
        page.replace("press-article-inner", "other-article-inner"),
        page.replace("<article>", "<main>")
            .replace("</article>", "</main>"),
    ] {
        let story = parse(&variant, "ja").text;
        assert!(story.starts_with(LEAD) && story.ends_with(DETAIL));
    }
    for bad in [
        page.replace("press-pre-ad-center", "press-pre-ad-center promo"),
        page.replace(
            "class='press-pre-ad-center'",
            "class='press-pre-ad-center' data-ad-slot='box'",
        ),
    ] {
        assert!(!parse(&bad, "ja").text.contains(DETAIL));
    }
}

// A platform's layout label can describe all of its article components.
// Verify the headline and lead before letting it contribute any prose.
#[test]
fn layout_names_do_not_overrule_the_publishers_declared_story() {
    let title = "地元の教育委員会が新しい通学路を発表";
    let intro = format!("<meta property='og:type' content='article'><meta property='og:title' content='{title}'><meta property='og:description' content='{LEAD}'>");
    let paragraphs = format!("<p>{LEAD}</p><p>{DETAIL}</p><div class='ad-slot'><p>{AD}</p></div>");
    for layout in [
        format!("<div class='social-bottom'><div id='news-social-rail'><article><h1>{title}</h1><div itemprop='articleBody'>{paragraphs}</div></article></div></div>"),
        format!("<h1>{title}</h1><div class='ad-body-wrap ad-social'><main class='ad-main'><div class='ad-article-content'>{paragraphs}</div></main></div>"),
    ] {
        let page = format!("{intro}{layout}");
        let body = parse(&page,"ja").text;
        assert_eq!(body,format!("{LEAD}\n\n{DETAIL}"));
        for invalid in [
            page.replace("<p>", "<p hidden>"),
            page.replace("content='article'", "content='website'"),
            format!("<meta property='og:title' content='Other report'>{page}"),
            page.replace("<h1>", "<h1 hidden>"),
            page.replace("<h1>", "<h1 data-status='draft'>"),
            page.replace(&format!("<h1>{title}</h1>"),&format!("<h1><span hidden>{title}</span></h1>")),
            page.replace(&format!("<p>{DETAIL}</p>"), &format!("<p data-private='true'>{DETAIL}</p>")),
            page.replace(&format!("<p>{DETAIL}</p>"), &format!("<p><span data-status='draft'>{DETAIL}</span></p>")),
            format!("<meta name='access' content='paid'>{page}"),
            page.replace("itemprop='articleBody'", "itemprop='articleBody' data-access='private'").replace("class='ad-article-content'", "class='ad-article-content' data-access='private'"),
            format!("<meta itemprop='isAccessibleForFree' content='false'>{page}"),
            format!(r#"<script type="application/json">{{"requiresSubscription":true}}</script>{page}"#),
            page.replacen(LEAD,DETAIL,1),
            page.replace(&format!("<h1>{title}"),"<h1>別の記事"),
            format!("{intro}<aside>{layout}</aside>"),
            format!("{intro}<div data-access='paid'>{layout}</div>"),
            format!("{intro}<div class='related'>{layout}</div>"),
            format!("{intro}<div hidden>{layout}</div>"),
            format!("{intro}<div data-ad-slot='advertising'>{layout}</div>"),
            format!(r#"<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":false}}</script>{page}"#),
        ] {
            assert!(!parse(&invalid,"ja").text.contains(DETAIL),"{invalid}");
        }
    }
}

#[test]
fn an_identical_lead_in_a_second_card_never_replaces_the_selected_article() {
    let original = format!("<meta property='og:type' content='article'><meta property='og:title' content='School plan'><meta property='og:description' content='{LEAD}'><article><h1>School plan</h1><div itemprop='articleBody'><p>{LEAD}</p><p>{DETAIL}</p></div></article>");
    let card = format!("<div class='social-rail'><article><div itemprop='articleBody'><h2>Related</h2><p>{LEAD}</p><p>{}</p><p>{}</p></div></article></div>",AD.repeat(6), AD.repeat(3));
    let text = parse(&format!("{original}{card}"), "ja").text;
    assert!(text.contains(DETAIL) && !text.contains(AD), "{text}");
}

#[test]
fn a_line_break_in_the_lead_does_not_change_the_story() {
    let page = format!("<meta property='og:type' content='article'><meta property='og:title' content='改建校舍'><meta property='og:description' content='{LEAD}{DETAIL}'><h1>改建校舍</h1><div class='ad-body-wrap'><div class='ad-article-content'><p>{LEAD}<br>{DETAIL}</p><p>工程將於今年九月開工，學校已經確認新的開學日期。</p></div><section class='premium-content'><p>{}</p></section></div>",AD.repeat(6));
    let story = parse(&page, "zh").text;
    assert!(
        story.contains(LEAD) && story.contains(DETAIL) && story.contains("今年九月"),
        "{story}"
    );
    assert!(!story.contains(AD));
}
