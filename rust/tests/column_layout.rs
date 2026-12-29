use emalpha_newspaper::parse;

const COPY: &str = "<p>The finance ministry published an assessment of the proposed changes to investment rules on Thursday.</p><p>The report estimates that foreign investment could increase by twelve percent over the next three years.</p>";

#[test]
fn menu_state_on_main_layout_is_not_navigation() {
    let page = format!("<div class='third_menu_visible'><nav>{COPY}Menu offer</nav><main><h1>New investment rules</h1>{COPY}</main></div>");
    let expected = parse(COPY, "en").text;
    assert!(expected.contains("twelve percent"));
    assert_eq!(parse(&page, "en").text, expected);
    let alt = page.replace("third_menu_visible", "ad_menu_visible");
    assert_eq!(parse(&alt, "en").text, expected);
    assert!(
        parse(&alt.replace("<div ", "<div data-ad-slot='header' "), "en")
            .text
            .is_empty()
    );
    for bad in ["promo third_menu_visible", "menu"] {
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
    for layout in [
        page.replace("stickyend-", ""),
        page.replace("row ", "ad row "),
        page.replace("article", "section"),
        page.replace("col-md-4", "banner"),
    ] {
        assert_eq!(parse(&layout, "en").text, expected);
        let slot = layout.replacen("<div ", "<div data-ad-slot='box' ", 1);
        assert!(parse(&slot, "en").text.is_empty());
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
    let label = page.replace("class='share'", "class='ad share'");
    assert_eq!(parse(&label, "en").text, text);
    for bad in [
        page.replace("h1", "span"),
        page.replace("theme-FeatureArticle", "widget"),
        page.replace("class='share'", "class='ad share' data-ad-slot='rail'"),
    ] {
        assert!(!parse(&bad, "en").text.contains("twelve percent"));
    }
}

#[test]
fn article_with_ad_display_modifier_keeps_prose_only() {
    let page = "<div class='article-body ad-rewarddisp'><p>福井県は新しい経済計画を策定するため、地元の企業や専門家との意見交換を始めた。</p><div class='ad'><p>広告のお知らせです。詳しくはこちらをご覧ください。</p></div><p>新しい経済計画は来年度から五年間にわたって県内の企業の成長を支援する方針だ。</p><p>県は物価や賃金の上昇を踏まえて、今年度中に具体的な支援策を取りまとめる。</p></div>";
    let slotted = page.replace("class='ad'", "class='ad' data-ad-slot='inline'");
    let text = parse(&slotted, "ja").text;
    assert!(
        text.contains("福井県")
            && text.contains("五年間")
            && text.contains("支援策")
            && !text.contains("広告"),
        "{text}"
    );
    for label in [
        page.to_string(),
        page.replace("article-body", "widget"),
        page.replace("ad-rewarddisp", "ad-slot"),
    ] {
        let story = parse(&label, "ja").text;
        assert!(story.contains("福井県") && story.contains("五年間") && story.contains("支援策"));
        assert_eq!(
            story,
            parse(&label.replace("class='ad'", "class='box'"), "ja").text
        );
    }
    for bad in [
        page.replace(
            "class='article-body",
            "data-ad-slot='outer' class='article-body",
        ),
        page.replace("article-body", "article-body promo"),
        page.replace(
            "<div class='article-body",
            "<div hidden class='article-body",
        ),
    ] {
        assert!(parse(&bad, "ja").text.is_empty());
    }
}

#[test]
fn mixed_text_and_ad_column_preserves_wordpress_prose() {
    let page="<main><div class='columna-texto-y-ads'><div><p class='wp-block-paragraph'>El gobierno anunció nuevas medidas de apoyo para las empresas familiares.</p><div class='ad'><p>Compre ahora y consiga una oferta especial para toda la familia.</p></div><p class='wp-block-paragraph'>Los solicitantes podrán presentar la documentación desde el próximo lunes.</p><p class='wp-block-paragraph'>El plazo finalizará a mediados del mes de abril para todas las provincias.</p></div></div></main>";
    let slotted = page.replace("class='ad'", "class='ad' data-ad-slot='inline'");
    let text = parse(&slotted, "es").text;
    assert!(
        text.contains("gobierno")
            && text.contains("lunes")
            && text.contains("abril")
            && !text.contains("Compre"),
        "{text}"
    );
    for layout in [
        page.to_string(),
        page.replace("main", "section"),
        page.replace("wp-block-paragraph", "banner"),
        page.replace("texto-y-ads", "ads"),
    ] {
        let story = parse(&layout, "es").text;
        assert!(story.contains("gobierno") && story.contains("lunes") && story.contains("abril"));
        assert_eq!(
            story,
            parse(&layout.replace("class='ad'", "class='box'"), "es").text
        );
    }
    for bad in [
        page.replace("columna-", "promo columna-"),
        page.replacen("<div ", "<div data-ad-slot='outer' ", 1),
    ] {
        assert!(!parse(&bad, "es").text.contains("gobierno"));
    }
}
