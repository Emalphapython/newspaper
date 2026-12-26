use emalpha_newspaper::parse;
#[test]
fn layout_labels_require_article_or_editor_evidence() {
    let a="The bridge will reopen for the first time in three years after workers finished painting its towers on Monday.";
    let b="Traffic will resume in both directions at the weekend and the first bus will leave the station shortly after dawn.";
    let text = format!("{a}\n\n{b}");
    for layout in [
        "with-sticky-social",
        "c-page-sticky-ads",
        "mega_main_menu-2-2-3",
        "td-transition-content-and-menu",
        "off-canvas-menu-wrap",
    ] {
        let page =
            format!(r#"<div class="{layout}"><article><p>{a}</p><p>{b}</p></article></div>"#);
        assert_eq!(parse(&page, "en").text, text);
        assert_eq!(
            parse(&page.replace(layout, &format!("related {layout}")), "en").text,
            ""
        );
    }
    let page = format!(
        r#"<div id="breadcrumb-div"><h1>News from the city</h1><div class="ck-content"><p>{a}</p><p>{b}</p></div></div>"#
    );
    assert_eq!(parse(&page, "en").text, text);
    for invalid in [
        page.replace("ck-content", "menu"),
        page.replace("h1", "span"),
        page.replace("ck-content", "ck-content related"),
        page.replace("ck-content", "ck-content paywall"),
    ] {
        assert_eq!(parse(&invalid, "en").text, "");
    }
}
