use emalpha_newspaper::parse;

const COPY: &str = "<p>The finance ministry published an assessment of the proposed changes to investment rules on Thursday.</p><p>The report estimates that foreign investment could increase by twelve percent over the next three years.</p>";

#[test]
fn menu_state_on_main_layout_is_not_navigation() {
    let page = format!("<div class='third_menu_visible'><nav>{COPY}Menu offer</nav><main><h1>New investment rules</h1>{COPY}</main></div>");
    let expected = parse(COPY, "en").text;
    assert!(expected.contains("twelve percent"));
    assert_eq!(parse(&page, "en").text, expected);
    for bad in ["promo third_menu_visible", "menu", "ad_menu_visible"] {
        assert!(
            parse(&page.replace("third_menu_visible", bad), "en")
                .text
                .is_empty(),
            "{bad}"
        );
    }
    assert!(parse(&page.replace("main", "section"), "en")
        .text
        .is_empty());
}

#[test]
fn sticky_ad_boundary_wraps_the_story_and_sidebar() {
    let page = format!("<div class='row stickyend-div-gpt-ad-web-300x250-1'><div class='col-md-8'><article>{COPY}</article></div><div class='col-md-4'><div class='ad'>Sponsored offer {COPY}</div></div></div>");
    let expected = parse(COPY, "en").text;
    assert!(expected.contains("finance ministry"));
    assert_eq!(parse(&page, "en").text, expected);
    for blocked in [
        page.replace("stickyend-", ""),
        page.replace("row ", "ad row "),
        page.replace("article", "section"),
        page.replace("col-md-4", "banner"),
    ] {
        assert!(parse(&blocked, "en").text.is_empty());
    }
}

#[test]
fn menu_layout_has_a_separate_panel_and_story_page() {
    let page = format!("<div class='public-menu-layout'><div class='public-menu-page'><header>Menu</header><main><h1>New rules</h1><article>{COPY}</article></main></div><aside class='public-menu-panel'>{COPY} Other links</aside></div>");
    assert_eq!(parse(&page, "pl").text, parse(COPY, "pl").text);
    for bad in [
        page.replace("main", "section"),
        page.replace("article", "section"),
        page.replace("public-menu-page", "public-menu-page promo"),
        page.replace("aside", "section"),
    ] {
        assert!(parse(&bad, "pl").text.is_empty());
    }
}

#[test]
fn repeated_share_columns_need_a_headline_and_prose() {
    let page = format!("<div class='theme-FeatureArticle'><div class='share'><h1>New rules</h1></div><div class='share'><div><p>Officials have released their final report on proposed measures for the next financial year.</p>{COPY}</div></div><div class='share'><p>Forward this to your colleagues and sign up for our weekly newsletter today.</p></div></div>");
    let text = parse(&page, "en").text;
    assert!(
        text.contains("Officials") && text.contains("twelve percent") && !text.contains("Forward"),
        "{text}"
    );
    for bad in [
        page.replace("h1", "span"),
        page.replace("theme-FeatureArticle", "widget"),
        page.replace("class='share'", "class='ad share'"),
    ] {
        assert!(!parse(&bad, "en").text.contains("twelve percent"));
    }
}
