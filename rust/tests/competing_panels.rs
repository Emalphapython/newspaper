use emalpha_newspaper::parse;

const QUOTES: &str = "<p>동부 5100.00 상승 12.33 1.25%</p><p>서부 808.50 하락 -8.70 -1.05%</p><p>남부 2300.00 상승 13.40 0.63%</p>";
const NEWS: &str = "내년 데이터센터 건설을 위한 채권 발행 규모는 올해의 다섯 배를 넘을 것으로 전망됩니다. 기업들은 전력 공급을 늘리기 위해 추가 투자를 계획하고 있습니다.";

#[test]
fn repeated_quotes_do_not_outvote_a_story() {
    for tag in ["p", "li"] {
        let widget = QUOTES
            .replace("<p>", &format!("<{tag}>"))
            .replace("</p>", &format!("</{tag}>"))
            .repeat(3);
        let html = format!("<div>{widget}</div><article><p>{NEWS}</p></article>");
        assert_eq!(parse(&html, "ko").text, NEWS);
        assert!(parse(&format!("<div>{widget}</div>"), "ko").text.is_empty());
    }
}

#[test]
fn keep_market_reporting() {
    let story =
        "The main index rose 1.25% to 5100.00 after the central bank cut interest rates by 0.25%.";
    let article = format!("<article><p>{story}</p>{QUOTES}</article>");
    let text = parse(&article, "en").text;
    assert!(text.contains(story) && text.contains("808.50"), "{text}");
}

#[test]
fn image_sharing_layout_does_not_hide_main_copy() {
    let copy="新工厂的设备已经安装完成，相关部门表示新项目将在今年年底之前正式投入生产，为当地居民提供更多的就业机会。";
    let html=format!("<div class='js_img_share_area'><div id='main_content'><div><p>{copy}</p><p>公司将进一步加强技术创新，提升产品质量和生产效率，推动产业升级和经济发展。</p></div></div></div>");
    assert!(parse(&html, "zh").text.contains(copy));
    let labeled = html.replace("js_img_share_area", "js_img_share_area ad");
    assert_eq!(parse(&labeled, "zh").text, parse(&html, "zh").text);
    assert!(!parse(
        &labeled.replacen("<div ", "<div data-ad-slot='first' ", 1),
        "zh"
    )
    .text
    .contains(copy));
    for bad in ["related", "share", "footer"] {
        assert!(!parse(
            &html.replace("js_img_share_area", &format!("js_img_share_area {bad}")),
            "zh"
        )
        .text
        .contains(copy));
    }
}

#[test]
fn legal_notice_alone_is_not_reporting() {
    let notice="<div><p>Copyright Notice</p><p>This asset including all text and imagery is provided by Example. The publisher has not verified or endorsed the material and it is available to professional media customers for distribution.</p></div>";
    assert!(parse(notice, "en").text.is_empty());
    let news="The court ruled that the photographer owns the rights to the original pictures and can license them to the newspaper.";
    assert_eq!(
        parse(&format!("{notice}<article><p>{news}</p></article>"), "en").text,
        news
    );
}

#[test]
fn reject_standalone_browser_challenges_only() {
    let prompt = "Please enable JS and disable any ad blocker";
    assert!(parse(&format!("<p>{prompt}</p>"), "en").text.is_empty());
    let report = format!(
        "Users reported that the message '{prompt}' appeared on the website after the outage."
    );
    assert_eq!(
        parse(&format!("<article><p>{report}</p></article>"), "en").text,
        report
    );
}

#[test]
fn visible_summary_paragraph_beats_labeled_disclaimer() {
    let report = "今天公布的出口訂單數量比去年同期增長了百分之二十，創下了歷史新高。";
    let notice="<div class='disclaimer'><div><span>免責聲明</span><span>Disclaimer</span></div><div><pre>本報告內容僅供參考，客戶應審慎考量本身之需求與投資風險，本公司恕不負任何法律責任，亦不作任何保證。</pre></div></div>";
    let news = format!("<summary class='post-paragraph'>{report}</summary>");
    assert_eq!(
        parse(&format!("<div>{news}</div>{notice}"), "zh").text,
        report
    );
    assert!(parse(&format!("<details>{news}</details>{notice}"), "zh")
        .text
        .is_empty());
    assert!(parse(&format!("<div hidden>{news}</div>{notice}"), "zh")
        .text
        .is_empty());
}

#[test]
fn marked_story_beats_a_longer_list_of_linked_teasers() {
    let lead = "The council has approved a plan to build a new hospital on the east side of the city after a year of debate.";
    let detail = "Construction of the new emergency department is expected to start in the summer and take two years to finish.";
    let list = (1..=8).map(|i|format!("<li><dl><dt><a href='/news/{i}'>Other story {i}</a></dt><dd>The team has returned to the city after a successful trip to the other side of the country for the annual championships. The club announced a new deal for the following season.</dd></dl></li>")).collect::<String>();
    let article = format!("<div itemprop='articleBody'><p>{lead}</p><p>{detail}</p></div>");
    let html = format!("{article}<ul>{list}</ul>");
    assert_eq!(parse(&html, "en").text, format!("{lead}\n\n{detail}"));
    assert!(
        !parse(&format!("<div hidden>{article}</div><ul>{list}</ul>"), "en")
            .text
            .contains(lead)
    );
}

#[test]
fn live_updates_belong_to_the_requested_story() {
    let url = "https://example.org/markets/closing-prices-42658";
    let mut page = format!("<meta property='og:url' content='{url}'><article>");
    for (id,owner,news) in [
        ("701","42658","Markets closed lower after investors sold their shares in chip manufacturers at the end of trading."),
        ("702","31353","The football team won the title for the first time in a generation on Sunday afternoon."),
        ("703","42658","The House passed a bill that would tighten restrictions on the export of computer chips."),
        ("704","42658","Technology stocks opened higher on the first trading day after the holiday break."),
    ] {
        page.push_str(&format!("<div class='event' data-id='{id}'><time datetime='2026-12-22'>Today</time><div><h3><a class='event-link' href='/updates/{owner}/news-{id}'>Update</a></h3><div class='event-body'><p>{news}</p></div></div></div>"));
    }
    page.push_str("</article>");
    let text = emalpha_newspaper::parse_with_url(&page, url, "en").text;
    assert!(
        text.contains("closed lower")
            && text.contains("House passed")
            && text.contains("opened higher")
            && !text.contains("football"),
        "{text}"
    );
    let earlier = url.replace("closing-prices", "opening-prices");
    assert_eq!(
        emalpha_newspaper::parse_with_url(&page, &earlier, "en").text,
        text
    );
    for other in [
        url.replace("42658", "76543"),
        url.replace("example.org", "other.example"),
    ] {
        assert_ne!(
            emalpha_newspaper::parse_with_url(&page, &other, "en").text,
            text
        );
    }
    let hidden = page.replace(
        "<div class='event-body'><p>The House",
        "<div hidden class='event-body'><p>The House",
    );
    assert!(!emalpha_newspaper::parse_with_url(&hidden, url, "en")
        .text
        .contains("House passed"));
}
