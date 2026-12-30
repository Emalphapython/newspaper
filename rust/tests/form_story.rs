use emalpha_newspaper::parse;

fn page(title: &str, state: &str, lines: &[&str]) -> String {
    let rows = lines
        .iter()
        .map(|s| format!("<p>{s}</p><br>"))
        .collect::<String>();
    format!(
        "<title>{title}</title><meta property='og:type' content='website'>\
        <table><tr><td><div><form action='./report' method='POST'>{state}\
          <table><tr><td><div><div><h1>{title}</h1></div>\
          <div><p>Daily press</p><span>{rows}</span></div></div></td></tr></table>\
          <div><p>Unrelated information about our daily newsletter and the subscription options offered to readers.</p></div>\
        </form></div></td></tr></table>"
    )
}

const STATE: &str = "<div><input type=hidden name=__VIEWSTATE value='secret field'></div>\
                     <div><input type=hidden name=__VIEWSTATEGENERATOR></div>";

#[test]
fn a_postback_column_keeps_the_report_and_its_short_rows() {
    let title = "استقرار أسعار الصرف في السوق المحلية";
    let lines = [
        "أعلن البنك المركزي أن سعر صرف الدولار استقر في السوق المحلية صباح الثلاثاء مع عودة مكاتب التحويل إلى العمل.",
        "وقالت مصادر مصرفية إن أسعار الشراء والبيع شهدت تغيراً طفيفاً مقارنة بنتائج جلسة يوم الاثنين.",
        "الدولار الأمريكي شراء 300", "الدولار الأمريكي بيع 301", "اليورو شراء 315", "اليورو بيع 316",
    ];
    let html = page(title, STATE, &lines);
    assert_eq!(parse(&html, "ar").text, lines.join("\n\n"));
    let spacer = format!(
        "<div style='opacity:1'><p><span>{}</span></p></div>",
        "&nbsp;".repeat(60)
    );
    let padded = html.replace("</h1></div>", &format!("</h1></div>{spacer}"));
    assert_eq!(parse(&padded, "ar").text, lines.join("\n\n"));
    let padded_credit = html.replace(
        "Daily press",
        &format!("Daily press{}", "&nbsp;".repeat(60)),
    );
    assert!(parse(&padded_credit, "ar")
        .text
        .contains(&lines.join("\n\n")));
}

#[test]
fn hidden_empty_textareas_outside_a_short_report_do_not_disqualify_it() {
    let title = "本地市場外幣匯率保持穩定";
    let lines = [
        "央行周二上午宣布，在主要交易所重新開放之後，本地市場的匯率保持穩定。",
        "交易員表示，與周一下午收市時相比，主要外幣的買賣價格只有輕微變化。",
        "新匯率將於明天起生效。",
    ];
    let html = page(title, "", &lines)
        .replace("<div><h1>", "<h1>")
        .replace("</h1></div>", "</h1>")
        .replace(
            "</form>",
            "<textarea style='DISPLAY: none'></textarea></form>",
        );
    assert_eq!(parse(&html, "zh").text, lines.join("\n\n"));
    assert!(parse(&html.replace("DISPLAY: none", ""), "zh")
        .text
        .is_empty());
}

#[test]
fn a_form_heading_does_not_make_a_search_result_or_grid_a_story() {
    let lines = [
        "Local traders said the price of grain fell after the markets reopened on Tuesday.",
        "The exchange reported that tighter controls on shipping would remain in place.",
    ];
    let title = "Grain prices fall on Tuesday";
    let html = page(title, STATE, &lines);
    assert_eq!(parse(&html, "en").text, lines.join("\n\n"));
    for other in [
        html.replace("<form ", "<form role='search' "),
        html.replace("<span>", "<span><input type='search'>"),
        html.replace("<span>", "<span><input type='password'>"),
        html.replace("<span>", "<span><button>Vote</button>"),
        html.replace(
            "<span>",
            "<span><h2><a href='/other'>Another story</a></h2>",
        ),
        html.replace("<span>", "<span role='feed'>"),
        html.replace("<span>", "<span data-status='draft'>"),
        html.replace("<span>", "<span data-article-url='/other'>"),
        html.replace("<h1>", "<h1 hidden>"),
        html.replace("<h1>", "<h1>Separate report</h1><h1>"),
        html.replace("<title>", "<title>Different report about "),
        html.replace(lines[1], lines[0]),
        page(title, STATE, &["USD 305.50", "EUR 401.98", "GBP 522.50"]),
    ] {
        assert!(parse(&other, "en").text.is_empty(), "{other}");
    }
}

#[test]
fn a_form_must_not_displace_the_report_that_won_without_it() {
    let heading = "Harbor allocates emergency funds on Monday";
    let outdated = "City officials said emergency funds for the harbor had been reduced to three percent on Monday.";
    let notice = "The board will vote on those lower fees for the following twelve months in the next meeting.";
    let update = "The city allocated six percent of its revenue on Monday to protect the harbor against floods.";
    let change = "Officials withdrew the earlier draft after residents asked for more funding for the project.";
    let next =
        "The new protection measures will take effect in September after the contract is awarded.";
    let outside = format!("<div><p>{update}</p><p>{change}</p><p>{next}</p></div>");
    let inside = format!("<div><p>{outdated}</p><p>{notice}</p></div>");
    let shell = format!(
        "<title>{heading}</title><form method='post'>{STATE}<h1>{heading}</h1>{inside}</form>"
    );
    for doc in [
        format!("{shell}{outside}"),
        format!(
            "{}{}",
            shell.replace(STATE, "<input type='hidden' name='token'>"),
            outside
        ),
    ] {
        let text = parse(&doc, "en").text;
        assert_eq!(text, [update, change, next].join("\n\n"));
    }
    for neg in [
        shell.replace("<form", "<meta name='premium' content='true'><form"),
        shell.replace("<form", "<meta name='access' content='private'><form"),
        shell.replace(&inside, &inside.replace("<div>", "<div class='archived'>")),
        shell.replace(STATE, "<input type='hidden' name='token'>"),
    ] {
        assert!(parse(&neg, "en").text.is_empty(), "{neg}");
    }
}

#[test]
fn a_registration_notice_cannot_become_article_text() {
    let title = "Floodplain hearing scheduled for Friday";
    let warning=[
        "We use cookies and similar technologies to improve your browsing experience across our services.",
        "Your privacy and safety matter to us when we store your personal details for future visits.",
    ];
    let prompt = page(title, STATE, &warning);
    assert!(parse(&prompt, "en").text.is_empty());
}

#[test]
fn a_matching_heading_does_not_make_a_privacy_policy_reporting() {
    let title = "Floodplain hearing scheduled for Friday";
    let notice = "<p>Our organisation handles the information that you provide in accordance with its privacy policy.</p><p>For more details on how your personal information is processed contact the support team.</p>";
    let doc=format!("<title>{title}</title><form method='post'>{STATE}<h1>{title}</h1><div>{notice}</div></form>");
    assert!(parse(&doc, "en").text.is_empty());
}

#[test]
fn a_matching_form_cannot_overrule_the_page_identity_or_a_withdrawn_paragraph() {
    let address = "https://news.example/markets/43";
    let lines = [
        "Local traders said the price of grain fell after the markets reopened on Tuesday.",
        "The exchange reported that tighter controls on shipping would remain in place.",
    ];
    let html = page("Grain prices fall on Tuesday", STATE, &lines);
    let read = |doc: &str| emalpha_newspaper::parse_with_url(doc, address, "en").text;
    assert_eq!(read(&html), lines.join("\n\n"));
    for tag in [
        "<link rel='canonical' href='https://news.example/markets/42'>",
        "<meta property='og:url' content='https://news.example/markets/42'>",
        "<meta property='og:title' content='Grain prices rise on Wednesday'>",
    ] {
        let doc = html.replace("</title>", &format!("</title>{tag}"));
        assert!(read(&doc).is_empty(), "{tag}");
    }
    for doc in [
        html.replace("<form ", "<form data-post-url='/markets/42' "),
        html.replace("<p>The exchange", "<p class='withdrawn'>The exchange"),
    ] {
        assert_ne!(doc, html);
        assert!(read(&doc).is_empty(), "{doc}");
    }
}

#[test]
fn a_stylesheet_can_hide_the_form_column_or_just_its_second_paragraph() {
    let lines = [
        "Local traders said the price of grain fell after the markets reopened on Tuesday.",
        "The exchange reported that tighter controls on shipping would remain in place.",
    ];
    let html = page("Grain prices fall on Tuesday", STATE, &lines);
    let read = |css: &str| parse(&format!("<style>{css}</style>{html}"), "en").text;
    assert_eq!(read(".unrelated {display:none}"), lines.join("\n\n"));
    assert!(read("form span {display:none}").is_empty());
    assert!(read("form p:last-of-type {visibility:hidden}").is_empty());
}

#[test]
fn alternate_routes_need_corroboration_and_cannot_drop_the_final_rate() {
    use emalpha_newspaper::parse_with_url;
    let url = "https://news.example/today/24242";
    let title = "Grain prices fall on Tuesday";
    let lead = "Local traders said the price of grain fell after the markets reopened on Tuesday.";
    let lines = [
        lead,
        "The exchange reported that tighter controls on shipping would remain in place.",
        "Purchase 39.7",
        "Sale 40.2",
    ];
    let html = page(title, STATE, &lines)
        .replace("<title>", "<title>Agriculture - ")
        .replace("</title>", &format!("</title><link rel='canonical' href='{url}'><meta property='og:url' content='https://news.example/archive/24242'><meta property='og:title' content='Agriculture - {title}'><meta property='og:description' content='{lead}'>"))
        .replace("<p>Sale 40.2</p><br>", "<p><span>Sale 40.2</span></p>");
    let read = |doc: &str| parse_with_url(doc, url, "en").text;
    assert_eq!(read(&html), lines.join("\n\n"));
    for other in [
        html.replace("/archive/24242", "/archive/24241"),
        html.replace("news.example/archive", "elsewhere.example/archive"),
        html.replace("og:description", "unused"),
        html.replace("rel='canonical'", "rel='alternate'"),
        html.replace("<p><span>Sale", "<p class='withdrawn'><span>Sale"),
    ] {
        assert_ne!(other, html);
        assert!(read(&other).is_empty(), "{other}");
    }
}

#[test]
fn ordinary_indentation_is_visible_but_offscreen_paragraphs_are_not() {
    let lines = [
        "Local traders said the price of grain fell after the markets reopened on Tuesday.",
        "The exchange reported that tighter controls on shipping would remain in place.",
    ];
    let page = page("Grain prices fall on Tuesday", STATE, &lines);
    let read = |indent| {
        parse(
            &page.replace("<p>", &format!("<p style='text-indent:{indent}'>")),
            "en",
        )
        .text
    };
    assert_eq!(read("2em"), lines.join("\n\n"));
    for off in ["-1000em", "9999px", "var(--off)"] {
        assert!(read(off).is_empty());
    }
}
#[test]
fn a_small_screen_media_rule_does_not_hide_the_desktop_article() {
    let lines = [
        "Local traders said the price of grain fell after the markets reopened on Tuesday.",
        "The exchange reported that tighter controls on shipping would remain in place.",
    ];
    let html = page("Grain prices fall on Tuesday", STATE, &lines);
    let read = |query: &str| {
        parse(&format!("<style>@media {query} {{form {{display:none}}}} @media (min-width:801px) {{form {{display:block}}}}</style>{html}"), "en").text
    };
    assert_eq!(
        read("screen and (min-width:0px) and (max-width:800px)"),
        lines.join("\n\n")
    );
    assert_eq!(read("(max-width: 720px)"), lines.join("\n\n"));
    for active in [
        "(min-width: 200px)",
        "(max-width: 1600px)",
        "(max-width: 800px), all",
        "(max-width: 100em)",
    ] {
        assert!(read(active).is_empty(), "{active}");
    }
}

#[test]
fn postback_quotes_keep_line_breaks_between_prices_and_markup_inside_prices() {
    let title = "Grain prices fall on Tuesday";
    let first = "Local traders said the price of grain fell after the markets reopened on Tuesday.";
    let second = "The exchange reported that tighter controls on shipping would remain in place.";
    for prices in [
        "39.7<br>40.2",
        "<span>39.</span><b>7</b><br/><strong>40</strong>.2",
        "39.7<br> <br>40.2",
    ] {
        let html = page(title, STATE, &[first, second, "Buy / Sell", prices]);
        assert_eq!(
            parse(&html, "en").text,
            [first, second, "Buy / Sell", "39.7 40.2"].join("\n\n"),
            "{prices}"
        );
    }
}
