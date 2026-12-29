use emalpha_newspaper::parse;

const LEAD: &str =
    "The Harwood reservoir readings show a rise to 47.82 metres on Friday after intense rainfall in the hills overnight.";
const FIRST: &str = "Harwood reservoir readings\nPeak height 47.82 20 May 2024\nLow height 40.65 1 June 2022\nPeak inflow 73.64 19 May 2023";
const CUE: &str = "Outlet volumes:";
const SECOND: &str = "Outlet volumes\nNorth gate 31.28\nSouth gate −3.97\nEast gate 41.10";

fn table(title: &str, rows: &[&[&str]]) -> String {
    let width = rows[0].len();
    let mut grid =
        format!("<table><tr><td colspan='{width}'><p><strong>{title}</strong></p></td></tr>");
    for row in rows {
        grid.push_str("<tr>");
        for value in *row {
            grid.push_str(&format!("<td><p><span>{value}</span></p></td>"));
        }
        grid.push_str("</tr>");
    }
    format!("{grid}</table>")
}

fn levels() -> String {
    table(
        "Harwood reservoir readings",
        &[
            &["Peak height", "47.82", "20 May 2024"],
            &["Low height", "40.65", "1 June 2022"],
            &["Peak inflow", "73.64", "19 May 2023"],
        ],
    )
}

fn flows() -> String {
    table(
        "Outlet volumes",
        &[
            &["North <em>gate</em>", "31.28"],
            &["South gate", "−3.97"],
            &["East gate", "41.10"],
        ],
    )
}

fn report() -> String {
    format!(
        "<div><p>{LEAD}</p><p>&nbsp;</p>{}<div></div><p><strong>{CUE}</strong></p><p></p>{}</div>",
        levels(),
        flows()
    )
}

#[test]
fn captioned_values_are_associated_with_selected_prose() {
    let expected = [LEAD, FIRST, CUE, SECOND].join("\n\n");
    let body = parse(&report(), "en");
    assert_eq!(body.text, expected);
    assert_eq!(body.publish_date, None);
    for number in ["−47,82", "٤٧٫٨٢", "+47.82%"] {
        assert_eq!(
            parse(&report().replace("47.82", number), "en").text,
            expected.replace("47.82", number)
        );
    }
    let styled = format!(
        "<style>div {{position:relative}} .banner {{opacity:0}}</style>{}",
        report()
    );
    assert_eq!(parse(&styled, "en").text, expected);
    let page = report().replace(
        "Harwood reservoir readings show a rise to",
        "<a href='/lake'>Harwood reservoir</a> readings show a rise to",
    );
    assert_eq!(parse(&page, "en").text, expected);
}

#[test]
fn a_single_table_can_also_have_a_native_caption() {
    let expected = [LEAD, FIRST].join("\n\n");
    let table = levels();
    let native = table
        .replace("<tr><td colspan='3'><p><strong>", "<caption>")
        .replace("</strong></p></td></tr>", "</caption>");
    for (wrapper, grid) in [("section", &table), ("article", &native)] {
        let html = format!("<{wrapper}><p>{LEAD}</p>{grid}</{wrapper}>");
        assert_eq!(parse(&html, "en").text, expected, "{wrapper}");
    }
    // When ordinary scoring already included the cells, leave them intact.
    let article = format!("<article><p>{LEAD}</p>{table}</article>");
    assert_eq!(parse(&article, "en").text.matches("73.64").count(), 1);
}

#[test]
fn a_linked_subject_and_hard_breaks_can_precede_a_table() {
    let intro =
        "سجّلت صادرات ميناء النور رقماً جديداً يوم الجمعة حيث بلغ إجمالي الصادرات في شهر واحد 83.45 مليون طن.";
    let end = "وأعلنت إدارة الميناء أن ارتفاع الصادرات جاء بعد افتتاح رصيف جديد في بداية العام.";
    let cargo = table(
        "أداء صادرات ميناء النور",
        &[
            &["أعلى كمية", "83.45"],
            &["أدنى كمية", "12.03"],
            &["المتوسط الشهري", "48.12"],
        ],
    );
    let html = format!("<div><p dir='rtl'>{intro}<br><br>{end}</p><p>&nbsp;</p>{cargo}</div>")
        .replacen("ميناء النور", "<a href='/report'>ميناء النور</a>", 1);
    let body = parse(&html, "ar").text;
    assert_eq!(body, format!("{intro}\n\n\n\n{end}\n\nأداء صادرات ميناء النور\nأعلى كمية 83.45\nأدنى كمية 12.03\nالمتوسط الشهري 48.12"));
}

#[test]
fn a_caption_or_a_similar_amount_alone_is_not_evidence() {
    let page = report();
    for edit in [
        page.replacen(
            "Harwood reservoir readings",
            "Westbrook reservoir readings",
            1,
        ),
        page.replacen("Harwood reservoir readings", "Harwood reservoir levels", 1),
        page.replacen("Harwood reservoir readings", "Harwood reservoir", 1),
        page.replacen("47.82", "147.82", 1),
        page.replacen("47.82", "47.820", 1),
        page.replacen("47.82", "−47.82", 1),
        page.replacen("47.82", "47.82%", 1),
        page.replacen("47.82", "47.<em>82</em>", 1),
        page.replacen("<table>", "Withdrawn<table>", 1),
        page.replacen("<table>", "<!-- correction --><table>", 1),
        page.replacen("<table>", "</div><div><table>", 1),
        page.replace("colspan='3'", "colspan='2'"),
        page.replace("40.65", "40.6<strong>5</strong>"),
    ] {
        let text = parse(&edit, "en").text;
        assert!(!text.contains("73.64") && !text.contains("31.28"), "{text}");
    }
    for edit in [
        page.replace(CUE, "Other cities:"),
        page.replace(CUE, "NonOutlet volumes:"),
        page.replace(CUE, "Outlet volumes."),
        page.replace(CUE, ""),
        page.replace(
            "<strong>Outlet volumes</strong>",
            "<strong>Other cities</strong>",
        ),
        page.replace(&flows(), &format!("<aside>{}</aside>", flows())),
    ] {
        let text = parse(&edit, "en").text;
        assert!(!text.contains("31.28"), "{text}");
    }
}

#[test]
fn a_single_changed_word_can_name_a_different_subject() {
    for (story, other) in [
        ("North Ridge Airport", "South Ridge Airport"),
        ("Harwood Bank North", "Harwood Bank South"),
        ("Bank of the East", "Bank of the West"),
        ("شركة النهر الكبير", "شركة النهر الجنوبي"),
    ] {
        let page = report()
            .replace("Harwood reservoir readings", other)
            .replacen(other, story, 1);
        for html in [
            page.clone(),
            page.replacen(story, &format!("<a href='/x'>{story}</a>"), 1),
        ] {
            assert!(
                !parse(&html, "en").text.contains("73.64"),
                "{story} vs {other}"
            );
        }
    }
}

#[test]
fn visible_static_tables_only() {
    let page = report();
    for attr in [
        "class='stock-widget'",
        "class='ticker'",
        "class='market-dashboard'",
        "class='recommendations'",
        "class='withdrawn'",
        "class='unrelated'",
        "style='transform:scale(0)'",
        "style='color:#abcdef00'",
        "style='text-indent:-10000px'",
        "aria-live='polite'",
        "data-ticker='true'",
        "role='presentation'",
        "role='complementary'",
        "hidden",
        "aria-hidden=true",
        "class=related",
        "class=sponsored",
        "data-post-url='/other'",
        "data-story-id='other'",
        "data-access='private'",
        "style='display:none'",
        "style='text-decoration:line-through'",
        "style='opacity:0'",
        "style='visibility:collapse'",
        "onclick='change()'",
        "data-ad-slot='7'",
    ] {
        let edit = page.replace("<table>", &format!("<table {attr}>"));
        assert_eq!(parse(&edit, "en").text, LEAD, "{attr}");
    }
    for edit in [
        page.replace("40.65", "<a href='/other'>40.65</a>"),
        page.replace("40.65", "<span hidden>−</span>40.65"),
        page.replace("40.65", "<del>40.65</del>"),
        page.replace("40.65", "40.65<sup>1</sup>"),
        page.replace("40.65", "<span class='premium'>40.65</span>"),
        page.replace("<p>&nbsp;", "<p data-access='private'>&nbsp;"),
        format!("<style>tr td {{display:none}}</style>{page}"),
        format!("<meta name='access' content='private'>{page}"),
        format!("<meta name='premium' content='true'>{page}"),
        format!("<style>td::before {{content:'−'}}</style>{page}"),
        format!("<style>td {{opacity:0}}</style>{page}"),
        format!("<style>td {{visibility:collapse}}</style>{page}"),
        format!("<div class='paywall'></div>{page}"),
        format!("<script type='application/ld+json'>{{\"@type\":\"NewsArticle\",\"isAccessibleForFree\":false}}</script>{page}"),
    ] {
        assert_eq!(parse(&edit, "en").text, LEAD);
    }
    for edit in [
        page.replace("31.28", "<span hidden>31.28</span>"),
        page.replace(
            "<strong>Outlet volumes:",
            "<strong class='related'>Outlet volumes:",
        ),
        page.replace("31.28", "<span data-access='private'>31.28</span>"),
    ] {
        assert!(!parse(&edit, "en").text.contains("31.28"));
    }
}

#[test]
fn a_link_cannot_drop_the_beginning_of_a_name() {
    for first in ["North", "East", "Great"] {
        let page = report().replacen(
            "Harwood reservoir readings",
            &format!("{first} Ridge <a href='/firm'>Power Group</a>"),
            1,
        );
        let other = page.replace("Harwood reservoir readings", "South Ridge Power Group");
        let same = page.replace(
            "Harwood reservoir readings",
            &format!("{first} Ridge Power Group"),
        );
        assert!(!parse(&other, "en").text.contains("73.64"));
        assert!(parse(&same, "en").text.contains("73.64"));
    }
}

#[test]
fn signs_and_scales_across_word_and_element_boundaries() {
    for value in [
        "− 47.82",
        "-&nbsp;47.82",
        "<strong>−</strong> 47.82",
        "+&#8239;47.82",
        "( 47.82 )",
        "47.82 %",
        "47.82&nbsp;%",
        "47.82 <span>٪</span>",
    ] {
        let edited = report().replacen("47.82", value, 1);
        assert!(!parse(&edited, "en").text.contains("73.64"), "{value}");
    }
}

#[test]
fn one_caption_and_unambiguous_cell_associations() {
    let native = levels()
        .replace("<tr><td colspan='3'><p><strong>", "<caption>")
        .replace("</strong></p></td></tr>", "</caption>");
    let page = format!("<div><p>{LEAD}</p>{native}</div>");
    for edited in [
        page.replace("</caption>", "</caption><caption>Withdrawn</caption>"),
        page.replace(
            "<td><p><span>Peak height</span></p></td>",
            "<th id='high'><p><span>Peak height</span></p></th>",
        )
        .replace("<td><p><span>40.65", "<td headers='high'><p><span>40.65"),
        page.replace(
            "<td><p><span>Peak height</span></p></td>",
            "<th id='high'><p><span>Peak height</span></p></th>",
        )
        .replace("<td><p><span>1 June", "<td headers='high'><p><span>1 June"),
    ] {
        assert_eq!(parse(&edited, "en").text, LEAD);
    }
    let styled = page
        .replace("<tr>", "<tr role='row'>")
        .replace("<td>", "<td role='cell'>");
    assert_eq!(parse(&styled, "en").text, format!("{LEAD}\n\n{FIRST}"));
}

#[test]
fn cells_with_separate_words_do_not_concatenate_a_label_or_date() {
    for (before, after) in [
        (
            "<p><span>Peak height</span></p>",
            "<p>Peak</p><p>height</p>",
        ),
        (
            "<p><span>1 June 2022</span></p>",
            "<p>1 June</p><p>2022</p>",
        ),
    ] {
        assert_eq!(
            parse(&report().replace(before, after), "en").text,
            [LEAD, FIRST, CUE, SECOND].join("\n\n")
        );
    }
}

#[test]
fn unrelated_followups_do_not_hide_the_verified_table() {
    let styled = format!(
        "<style>table:last-child td {{display:none}}</style>{}",
        report()
    );
    assert_eq!(parse(&styled, "en").text, format!("{LEAD}\n\n{FIRST}"));

    for (intro, title, attr) in [
        ("Advertisement for Canyon Group", "Canyon Group", ""),
        ("See also Canyon Group", "Canyon Group", ""),
        ("Market dashboard", "Market dashboard", ""),
        ("Other stories", "Other stories", ""),
        ("Withdrawn forecasts", "Withdrawn forecasts", ""),
        ("Canyon Group", "Canyon Group", "class='next-story'"),
        ("Canyon Group", "Canyon Group", "class='marketDashboard'"),
        ("Canyon Group", "Canyon Group", "class='relatedStories'"),
        ("Canyon Group", "Canyon Group", "class='market-dashboard'"),
        ("Canyon Group", "Canyon Group", "class='related-stories'"),
    ] {
        let grid = flows()
            .replace("Outlet volumes", title)
            .replace("<table>", &format!("<table {attr}>"));
        let page = format!(
            "<div><p>{LEAD}</p>{}<p><strong>{intro}:</strong></p>{grid}</div>",
            levels()
        );
        assert_eq!(
            parse(&page, "en").text,
            format!("{LEAD}\n\n{FIRST}"),
            "{intro} {attr}"
        );
    }
}

#[test]
fn one_price_does_not_identify_a_longer_name_or_an_independent_widget() {
    let intro="On Monday Hill Trust traded at 47.82 after the board confirmed its acquisition of the regional lender.";
    let grid = levels().replace("Harwood reservoir readings", "Hill Trust");
    let page = format!("<div><p>{intro}</p>{grid}</div>");
    assert!(parse(&page, "en").text.contains("73.64"));
    for edit in [
        page.replacen("Hill Trust", "North Hill Trust", 1),
        page.replacen("Hill Trust", "Hill Trust Holdings", 1),
        page.replace("Hill Trust", "average price"),
        page.replace("<table>", "<table class='marketDashboard'>"),
        page.replace("<table>", "<table class='relatedStories'>"),
        page.replace("<table>", "<table class='next-story'>"),
        page.replace("<table>", "<table class='stock-watchlist'>"),
        page.replace("40.65", "<span class='minus'>40.65</span>"),
    ] {
        assert!(!parse(&edit, "en").text.contains("73.64"), "{edit}");
    }
}

#[test]
fn generated_signs_matter_only_on_the_selected_figures() {
    let data = report().replace("40.65", "<span class='reading'>40.65</span>");
    let prior = format!("<style>.reading::before {{ content /* sign */ : '−' }}</style>{data}");
    assert!(!parse(&prior, "en").text.contains("40.65"));
    for hidden in [
        ".icon::before,.reading{display:none;content:'x'}",
        ".reading{color:rgba(0,0,0,0)}",
        ".reading{scale:0}",
    ] {
        let page = format!("<style>{hidden}</style>{data}");
        assert!(!parse(&page, "en").text.contains("40.65"), "{hidden}");
    }
    for style in [
        ".unrelated-icon::after {content:'−'}",
        ".clearfix:after {content:'';display:table}",
        "td { font-size:0.95em;vertical-align:middle }",
    ] {
        let styled = format!("<style>{style}</style>{data}");
        assert_eq!(
            parse(&styled, "en").text,
            [LEAD, FIRST, CUE, SECOND].join("\n\n"),
            "{style}"
        );
    }
}

#[test]
fn a_standalone_report_can_supply_its_own_layout_evidence() {
    let report = format!("<p>{LEAD}</p><p>&nbsp;</p>{}", levels());
    let expected = format!("{LEAD}\n\n{FIRST}");
    for attr in [
        "class='drawer-menu-shell'",
        "id='rail_navigation_slot'",
        "class='social-layout-column'",
    ] {
        let page = format!("<div {attr}>{report}</div>");
        assert_eq!(parse(&page, "en").text, expected, "{attr}");
    }
    let page = format!("<div class='drawer-menu-shell'>{report}</div>");
    for control in [
        page.replace("drawer-menu-shell", "menu"),
        page.replace("drawer-menu-shell", "drawer-menu-shell promo"),
        page.replace("drawer-menu-shell", "drawer-menu-shell stock-watchlist"),
        page.replace("<div ", "<div role='navigation' "),
        page.replace("<div ", "<div data-access='private' "),
        page.replace("<div ", "<div hidden "),
        page.replace("</div>", "<button>Open menu</button></div>"),
        page.replace("</div>", "<nav><a href='/'>Home</a></nav></div>"),
        page.replace("</div>", "Withdrawn</div>"),
        page.replace("<table>", "<table hidden>"),
        page.replace("40.65", "<a href='/other'>40.65</a>"),
        page.replacen("47.82", "−47.82", 1),
        page.replacen("Harwood", "Millford", 1),
        format!("<style>td {{display:none}}</style>{page}"),
        format!("<meta name='access' content='private'>{page}"),
        format!("<main><p>The airport has reopened after technicians completed the required repairs to its main runway.</p></main>{page}"),
    ] {
        assert!(!parse(&control, "en").text.contains("reservoir"), "{control}");
    }
}

#[test]
fn every_standalone_observation_needs_a_complete_calendar_date() {
    let grid = levels();
    let native = grid
        .replace("<tr><td colspan='3'><p><strong>", "<caption>")
        .replace("</strong></p></td></tr>", "</caption>");
    for table in [&grid, &native] {
        let html = format!("<div class='drawer-menu-shell'><p>{LEAD}</p>{table}</div>");
        for date in ["20 May 2024", "2024-05-20", "20/05/2024", "20.05.2024"] {
            let page = html.replace("20 May 2024", date);
            let expected = FIRST.replace("20 May 2024", date);
            assert_eq!(parse(&page, "en").text, format!("{LEAD}\n\n{expected}"));
        }
        for invalid in [
            "19.99",
            "3-6 users",
            "20 May 24",
            "31 February 2024",
            "20 May 2024 only",
        ] {
            let page = html.replace("20 May 2024", invalid);
            assert!(parse(&page, "en").text.is_empty(), "{page}");
        }
    }
}

#[test]
fn a_sales_grid_cannot_identify_a_report() {
    let caption = "Market Insights";
    let line = "Get our Market Insights newsletter for only 12.35 dollars a month and receive every report from our team.";
    let plan = table(
        caption,
        &[
            &["Monthly", "12.35"],
            &["Quarterly", "31.25"],
            &["Annual", "99.23"],
        ],
    );
    let discounts = table(
        caption,
        &[
            &["Monthly", "12.35", "19.99"],
            &["Quarterly", "31.25", "49.99"],
            &["Annual", "99.23", "199.99"],
        ],
    );
    let report = format!(
        "<div class='drawer-menu-shell'><p>{LEAD}</p>{}</div>",
        levels()
    );
    for html in [
        format!("<div class='social-layout-column'><p>{line}</p>{plan}</div>"),
        format!("<div class='social-layout-column'><p>{line}</p>{discounts}</div>"),
        format!("<title>Foreign ministry announces reforms</title>{report}"),
        format!("<meta property='og:description' content='The cost of public transport will rise in June.'>{report}"),
        format!("<link rel='canonical' href='https://daily.example/other'>{report}"),
        format!("<div class='social-layout-column'><p>Subscribe to our {caption} newsletter for only 12.35 dollars a month to read this report.</p>{plan}</div>"),
    ] {
        assert!(parse(&html,"en").text.is_empty(),"{html}");
    }
}
