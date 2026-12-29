use emalpha_newspaper::parse_with_url;

const URL: &str = "https://news.example/markets";
const TITLE: &str = "沿海运输指数跌幅达3%";
const BRIEF: &str =
    "沿海运输指数下跌3%，综合指数下跌0.45%。北方航运下跌超过8%，多家港口公司的跌幅也居前。";
const NOTICE: &str = "读者应自行核实所有资料，网站上的个人观点只代表作者本人。本网站提供的资讯仅供参考，使用本网站资料产生的后果由使用者自行承担。请勿向陌生人提供电话号码和其他个人资料，谨防受骗。使用者须自行承担市场波动和交易风险，任何情况下均不应把提供的参考资料用于代替个人独立判断或专业投资建议。";

fn read(html: &str) -> String {
    parse_with_url(html, URL, "zh").text
}

fn column() -> String {
    format!(
        "<title>{TITLE}</title><div class='article'><div><h1>{TITLE}</h1></div>\
         <div class='article-body'><div><p>2026年8月30日 10:30</p><p>来源：运输协会</p>\
         <p>{BRIEF}</p><p>文章来源：运输协会</p></div></div></div><div>{NOTICE}</div>"
    )
}

#[test]
fn keep_the_report_before_a_longer_notice_outside_the_article() {
    let html = column();
    for page in [
        html.clone(),
        html.replace("article-body", "story-body"),
        html.replace("</title>", "_通讯社</title>").replace(
            "</div></div></div>",
            "</div><div><p>作者可以继续添加内容！</p></div></div></div>",
        ),
        html.replace(TITLE, "沿海运输指数下跌3%"),
    ] {
        assert_eq!(read(&page), format!("{BRIEF}\n\n{NOTICE}"));
    }
}

#[test]
fn a_declared_body_does_not_override_conflicting_or_hidden_content() {
    let page = column();
    for attr in [
        "hidden",
        "data-access='paid'",
        "aria-hidden='true'",
        "data-status='draft'",
        "data-ad-slot='rail'",
        "data-story-url='/another'",
        "data-sponsored='true'",
        "style='display:none'",
    ] {
        let disputed = page.replace(
            "<div class='article-body'",
            &format!("<div {attr} class='article-body'"),
        );
        assert!(!read(&disputed).contains(BRIEF), "{attr}");
    }
    for disputed in [
        page.replace(TITLE, "股市今日早盘快讯"),
        page.replace(TITLE, "沿海运输指数下跌13%"),
        page.replace(
            "<title>",
            "<meta property='og:title' content='另一个标题'><title>",
        ),
        page.replace("<h1>", "<h1 hidden>"),
        page.replace("</title>", " 的报道有误</title>"),
        page.replace("<title>", "<link rel='canonical' href='/another'><title>"),
        page.replace("<h1>", "<h1><a href='/elsewhere'>")
            .replace("</h1>", "</a></h1>"),
        format!("<meta name='access' content='paid'>{page}"),
    ] {
        assert_eq!(read(&disputed), NOTICE, "{disputed}");
    }
}

#[test]
fn do_not_displace_a_reported_continuation() {
    let page = column();
    let update = "沿海运输指数下跌3%的报道有误，经核实跌幅实际为0.3%。协会已经公布更正后的完整数据，确认北方航运的运量与上月相同。";
    for other in [
        format!("<p>{update}</p><p>{NOTICE}</p>"),
        format!("{update}{NOTICE}"),
    ] {
        let text = read(&page.replace(NOTICE, &other));
        assert!(text.contains(update), "{text}");
    }
}

#[test]
fn the_verified_column_keeps_a_short_correction() {
    let correction = "更正，请以3.5%为准。";
    let page = column().replace(
        &format!("{BRIEF}</p>"),
        &format!("{BRIEF}</p><p>{correction}</p>"),
    );
    assert_eq!(read(&page), format!("{BRIEF}\n\n{correction}"));
}

#[test]
fn a_marked_brief_can_use_a_spaced_language() {
    let title = "Harbor railway cuts fares by 8%";
    let news = "Harbor railway cuts fares by 8% today. Only monthly passes qualify.";
    let notice = "All views expressed here are those of the individual contributors and may differ from the views of this publication. Check all information before using it for a decision.";
    let page = format!(
        "<title>{title} | Observer</title><div class='article'><h1>{title}</h1>\
         <div class='post-body'><p>{news}</p></div></div><div>{notice}</div>"
    );
    assert_eq!(
        parse_with_url(&page, URL, "en").text,
        format!("{news}\n\n{notice}")
    );
}

#[test]
fn indentation_outside_dated_links_cannot_make_them_score_as_reporting() {
    let first = "Gmina ogłosiła przetarg na zakup czterech działek o łącznej powierzchni 25 300 metrów kwadratowych.";
    let last = "Kupujący musi wpłacić wadium w wysokości 10 procent ceny do 18 stycznia.";
    let story = format!("<div><p>{first}</p><p>{last}</p></div>");
    for space in ["", "\n                                        "] {
        let links = (1..=12)
            .map(|i| {
                format!(
                    "<li>{space}<span>{i:02}/12</span>{space}<span><a href='/news/{i}'>\
                 Zmiany w komunikacji. Autobusy wracają na dworzec w piątek</a></span>{space}</li>"
                )
            })
            .collect::<String>();
        let html = format!("<div><ul>{links}</ul></div>{story}");
        assert_eq!(
            parse_with_url(&html, URL, "pl").text,
            format!("{first}\n\n{last}")
        );
    }
}

#[test]
fn indentation_inside_a_citation_does_not_erase_list_reporting() {
    let fact = "The committee voted 8 to 3 to change the deadline in the";
    for space in ["", "\n                                        "] {
        let html =
            format!("<ul><li>{fact} <a href='/record'>{space}public record.{space}</a></li></ul>");
        assert_eq!(
            parse_with_url(&html, URL, "en").text,
            format!("{fact} public record.")
        );
    }
}

#[test]
fn a_long_company_link_must_not_suppress_the_price_change() {
    let name = "JPMorgan Chase & Co.";
    let change = "rose 5% to $192.70.";
    for pad in ["", "\n    "] {
        let page = format!("<article><ul><li>{pad}<a href='/company/0'>{name}</a> {change}{pad}</li></ul></article>");
        assert_eq!(
            parse_with_url(&page, URL, "en").text,
            format!("{name} {change}")
        );
    }
}

#[test]
fn linked_companies_in_a_market_roundup_keep_their_prices() {
    let prices = [
        (
            "Taiwan Semiconductor Manufacturing Co.",
            "gained 2.3% to $159.20.",
        ),
        ("Advanced Micro Devices, Inc.", "fell 7.5% to $113.40."),
        ("JPMorgan Chase & Co.", "rose 5% to $192.70."),
        ("International Business Machines", "rose 1% to $238.78."),
    ];
    let items = prices
        .iter()
        .enumerate()
        .map(|(i, (name, change))| {
            format!("<li>\n    <a href='/ticker/{i}'>{name}</a> {change}\n    </li>")
        })
        .collect::<String>();
    let page = format!("<article><p>The stock exchange published the closing figures after an unusually volatile session.</p><ul>{items}</ul></article>");
    let text = parse_with_url(&page, URL, "en").text;
    for (name, change) in prices {
        assert!(text.contains(&format!("{name} {change}")), "{text}");
    }
}

#[test]
fn a_financial_brief_cannot_erase_a_later_correction() {
    let correction = "更正，实际跌幅为0.3%。";
    let page = column();
    for html in [
        format!("{page}<p>{correction}</p>"),
        page.replace(NOTICE, &format!("{NOTICE}<p>{correction}</p>")),
        format!("{page}<div class='article-body'><p>{correction}</p></div>"),
    ] {
        let text = read(&html);
        assert!(text.contains(correction), "{text}");
    }
}

#[test]
fn do_not_drop_a_retraction_that_looks_like_a_notice() {
    let title = "Harbor railway cuts fares by 8%";
    let news = "Harbor railway cuts fares by 8% today. Only monthly passes qualify.";
    let update = "Correction. The company has withdrawn this announcement. Existing ticket prices will stay in force. A spokesperson said the statement was released in error and urged commuters to ignore it.";
    for class in ["correction", ""] {
        let page = format!(
            "<title>{title} | Observer</title><div class='article'><h1>{title}</h1>\
             <div class='post-body'><p>{news}</p></div></div><div class='{class}'>{update}</div>"
        );
        let text = parse_with_url(&page, URL, "en").text;
        assert!(text.contains(update), "{text}");
    }
}

#[test]
fn whitespace_in_ranked_links_cannot_displace_a_market_report() {
    let first = "Demand for electric vehicles fell by almost 4 percent last quarter, the trade association said on Monday.";
    let last = "Domestic factories plan to cut production by 2,400 vehicles next month following the fall in orders.";
    let title = "English market results on record bond turnover with yields up 12.3%";
    for indent in [
        "",
        "                    ",
        "\n                                      ",
    ] {
        let cards = (0..4).map(|i|format!("<li>{indent}{indent}{indent}<a href='/another/{i}'>{indent}<em>{i}</em>{indent}<strong>{title}</strong>{indent}</a>{indent}</li>")).collect::<String>();
        let html = format!("<title>Car demand falls in the final quarter</title><div><p>{first}</p><p>{last}</p></div><div><ul>{cards}</ul></div>");
        let text = parse_with_url(&html, URL, "en").text;
        assert_eq!(text, format!("{first}\n\n{last}"));
    }
}

#[test]
fn linked_prices_in_a_different_panel_cannot_replace_prose() {
    let first = "Demand for electric vehicles fell by almost 4 percent last quarter, the trade association said on Monday.";
    let last = "Domestic factories plan to cut production by 2,400 vehicles next month following the fall in orders.";
    for offer in ["from $49.99", "-22%", "earn 5% back"] {
        let cards = (0..4).map(|i|format!("<li><a href='/deals/{i}'>Save on flights to the islands this week {i}</a> {offer}</li>")).collect::<String>();
        let html = format!("<article><div><p>{first}</p><p>{last}</p></div></article><article><div><ul>{cards}</ul></div></article>");
        let text = parse_with_url(&html, URL, "en").text;
        assert!(text.contains(first) && text.contains(last), "{text}");
    }
}

#[test]
fn a_number_outside_the_link_does_not_make_the_headline_a_story() {
    let first = "Demand for electric vehicles fell by almost 4 percent last quarter, the trade association said on Monday.";
    let last = "Domestic factories plan to cut production by 2,400 vehicles next month following the fall in orders.";
    let title = "English market results on record bond turnover with yields up 12.3%";
    let pad = "\n                                        ";
    for prefix in ["1.", "01:00", "Jan 01"] {
        let cards = (0..4).map(|i|format!("<li><em>{prefix}</em><a href='/another/{i}'>{pad}<strong>{title}</strong>{pad}</a></li>")).collect::<String>();
        let html = format!("<title>Car demand falls in the final quarter</title><div><p>{first}</p><p>{last}</p></div><div><ul>{cards}</ul></div>");
        let text = parse_with_url(&html, URL, "en").text;
        assert_eq!(text, format!("{first}\n\n{last}"));
    }
}

#[test]
fn issuer_quotes_can_be_the_whole_report() {
    let company = "Harbor Railway Corporation";
    let update = "rose 5% to $192.70.";
    let item = format!("<li><a href='/company/0'>{company}</a> {update}</li>");
    let second =
        "<li><a href='/company/1'>Northern Manufacturing Industries</a> fell 4.9% to $52.50.</li>";
    for more in ["", second] {
        let html = format!("<article><ul>{item}{more}</ul></article>");
        let text = parse_with_url(&html, URL, "").text;
        assert!(text.starts_with(&format!("{company} {update}")), "{text}");
        if !more.is_empty() {
            assert!(text.ends_with("fell 4.9% to $52.50."), "{text}");
        }
    }
}

#[test]
fn unowned_link_lists_and_signup_links_do_not_prevent_a_retry() {
    for html in [
        "<ul><li><a href='/deal'>Search all holiday packages</a> from $49.</li></ul>",
        "<article><ul><li><a href='/account'>Subscribe to the daily newsletter</a> for updates.</li></ul></article>",
    ] {
        assert!(parse_with_url(html,URL,"en").text.is_empty());
    }
}

#[test]
fn a_linked_quotation_can_contain_a_denial() {
    let opening =
        "정부는 오늘 회의에서 지방 이전 계획을 발표했으며 다음 주에 세부 일정을 공개할 예정이다.";
    let quote = "계획을 승인했다는 보도는 사실이 아니다. 재검토를 요청했으며 언제 이전할지 결정한 바도 없다.";
    let ending = "위원회는 다음 회의에서 종사자들의 의견을 듣고 사업의 비용과 효과를 검토할 계획이라고 전했다.";
    let html = format!(
        "<html lang='ko'><title>정부의 이전 계획 발표</title><article><div><ul>\
         <li>{opening}</li><li>관계자는 “<a href='/interview'>{quote}</a>”고 말했다.</li>\
         <li>{ending}</li></ul></div></article></html>"
    );
    let text = parse_with_url(&html, URL, "ko").text;
    assert!(
        text.contains(opening) && text.contains(quote) && text.contains(ending),
        "{text}"
    );
}
