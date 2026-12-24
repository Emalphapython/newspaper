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
