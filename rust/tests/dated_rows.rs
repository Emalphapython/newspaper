use emalpha_newspaper::parse;

const OPEN: &str =
    "The regional council has released the findings of a year-long study of housing near the port.";
const CLOSE: &str =
    "The report will be considered at a public meeting in the town hall next month.";
const ROWS: [(&str, &str); 5] = [
    (
        "1996",
        "The council agrees to purchase land beside the old port.",
    ),
    (
        "April 2021",
        "Residents vote to keep the adjacent park open to the public.",
    ),
    ("June 14, 2024", "Construction begins."),
    (
        "June 17–19, 2024",
        "Several local groups question whether the new road is wide enough.",
    ),
    (
        "July 2024",
        "The planning officer asks the council to change the route.",
    ),
];

fn page(rows: &[(&str, &str)]) -> String {
    let grid = rows
        .iter()
        .map(|(date, event)| {
            format!("<div style='display:flex'><div>{date}</div><div>{event}</div></div>")
        })
        .collect::<String>();
    format!("<article><p>{OPEN}</p><section><h2>How the project developed</h2></section>\n<div>{grid}</div>\n<section><h2>Next steps</h2></section><p>{CLOSE}</p></article>")
}

#[test]
fn dates_and_brief_event_belong_to_the_selected_sequence() {
    let input = page(&ROWS).replace("<article>", "<article style='overflow-wrap:break-word'>");
    let article = parse(&input, "en");
    let dated = ROWS
        .map(|(date, event)| format!("{date} {event}"))
        .join("\n\n");
    assert_eq!(
        article.text,
        format!("{OPEN}\n\nHow the project developed\n\n{dated}\n\nNext steps\n\n{CLOSE}")
    );
    assert_eq!(article.publish_date, None);
}

#[test]
fn same_day_and_local_calendar_labels_keep_their_order() {
    let rows = [
        ("2019年4月5日","市議会は地域住民の話を聞くために、港のすぐ隣にある古い倉庫を説明会の会場として利用することにしました。"),
        ("2022年4月5日","住民投票の結果、港に隣接する公園は工事期間中も引き続き一般に開放されることが決まりました。"),
        ("2022年4月5日","新しい港の工事が始まりました。"),
        ("2022年4月5日","複数の地域団体は、新しい道路が緊急車両の通行に必要な幅を満たしているかどうか市議会に質問しました。"),
        ("2025年6月10日","都市計画の担当者は、新しい道路のルートを変更し、公園の出入り口を確保するよう市議会に求めました。"),
    ];
    let html = page(&rows)
        .replace("How the project developed", "計画の経緯")
        .replace(" style='display:flex'", "");
    let text = parse(&html, "ja").text;
    let rows = rows
        .map(|(date, event)| format!("{date} {event}"))
        .join("\n\n");
    assert!(text.contains(&rows), "{text}");
    assert_eq!(text.matches("2022年4月5日").count(), 3);
}

#[test]
fn exact_signed_text_is_distinct_from_a_signed_label() {
    let mut rows = ROWS;
    rows[2] = ("2024-06-14", "Rates fell from +3.25% to −0.25%.");
    let input = page(&rows).replace("display:flex", "display: flex");
    assert!(parse(&input, "en")
        .text
        .contains("2024-06-14 Rates fell from +3.25% to −0.25%."));
    for (i, amount) in ["1500", "2019", "2100", "2200", "3100"]
        .into_iter()
        .enumerate()
    {
        rows[i].0 = amount;
    }
    assert!(!parse(&page(&rows), "en").text.contains("2100 Rates"));
}

#[test]
fn ambiguous_rows_cannot_supply_dates_or_unselected_events() {
    let page = page(&ROWS);
    for change in [
        "<div hidden>",
        "<div aria-hidden=true>",
        "<div data-access=private>",
        "<div data-deleted=true>",
        "<div class=related>",
        "<div data-article-id=other>",
        "<div class=stale>",
        "<div style='text-decoration:line-through'>",
        "<div style='display:none'>",
        "<div style='font:0px Arial'>",
        "<div style='opacity:0'>",
        "<div style='order:1'>",
        "<div style='transform:scale(0)'>",
        "<div style='color:#00000000'>",
        "<div data-url='/other'>",
        "<div role=feed>",
        "<div role=tabpanel>",
        "<div itemprop=relatedLink>",
        "<div data-status=withdrawn>",
    ] {
        let edited = page.replace("<div>June 14", &format!("{change}June 14"));
        let text = parse(&edited, "en").text;
        assert!(
            !text.contains("June 17–19, 2024") && !text.contains("Construction begins."),
            "{change} {text}"
        );
    }
    for edit in [
        page.replace("1996", "-1996"),
        page.replace("April 2021", "+2021"),
        page.replace("June 14, 2024", "February 30, 2024"),
        page.replace("June 14, 2024", "June 20, 2024"),
        page.replace("June 14, 2024", "June 16–14, 2024"),
        page.replace("June 14, 2024", "June 14, 20<!--split-->24"),
        page.replace("Construction begins.", "<del>Construction begins.</del>"),
        page.replace("Construction begins.", "<a href='/more'>Other local stories.</a>"),
        page.replace("<div>June 14", "withdrawn<div>June 14"),
        page.replace("<div>June 14", "<!--withdrawn--><div>June 14"),
        page.replace("<div>June 14", "<div>Correction</div><div>June 14"),
        page.replace("<article>", "<article class='related'>"),
        page.replace("<article>", "<article class='old'>"),
        page.replace("</article>", "</article><article><h2>A different story</h2></article>"),
        page.replace("</section>\n<div>", "</section>Withdrawn<div>"),
        page.replace("<article>", "<script>var hidden='The article is elsewhere';</script><article data-story-url='/other'>"),
        page.replace("<article>", "<article data-publication-status=deleted>"),
        page.replace("<article>", "<meta name='access' content='private'><article>"),
        page.replace("<article>", "<style>div:first-child{display:none}</style><article>"),
        page.replace("<article>", "<style>div::before{content:'−'}</style><article>"),
        page.replace("<article>", "<script type='application/ld+json'>{\"@type\":\"NewsArticle\",\"isAccessibleForFree\":false}</script><article>"),
        page.replace("</section>\n<div>", "</section>\n<div class='related-news'>"),
        page.replace("</section>\n<div>", "</section><p>The previous schedule was withdrawn by the board.</p>\n<div>"),
    ] {
        let text = parse(&edit, "en").text;
        assert!(!text.contains("June 17–19, 2024"), "{edit} {text}");
    }
}

#[test]
fn a_styled_ordered_list_does_not_need_a_heading_or_flex_layout() {
    let lines = ROWS.map(|(d,e)|format!("<li class='record' data-kind='event'><div class='stamp'><strong>{d}</strong></div><p>{e}</p></li>")).join("");
    let input = format!("<style>.links{{display:none}} .record{{color:#333}}</style><article><p>{OPEN}</p><div class='news'><ol class='history'>{lines}</ol></div><p>{CLOSE}</p></article>");
    let expected = ROWS.map(|(d, e)| format!("{d} {e}")).join("\n\n");
    assert_eq!(
        parse(&input, "en").text,
        format!("{OPEN}\n\n{expected}\n\n{CLOSE}")
    );
    for edit in [
        input.replace(".links", ".stamp"),
        input.replace("color:#333", "text-decoration:line-through"),
        input.replace(
            "class='history'",
            "class='history' data-status='superseded'",
        ),
        input.replace("class='news'", "class='news' data-story-id='another'"),
        input.replace("class='record'", "class='record related'"),
        input.replace("<strong>1996", "<strong hidden>1996"),
        input.replace("1996", "−1996"),
        input.replace(
            "<p>Construction begins.</p>",
            "<p>Not in this report.</p><p>Correction.</p>",
        ),
    ] {
        assert!(
            !parse(&edit, "en").text.contains("June 17–19, 2024"),
            "{edit}"
        );
    }
}

#[test]
fn time_labels_must_agree_with_their_values_and_have_one_source() {
    let timed = ROWS
        .map(|(d, e)| format!("<div><time>{d}</time><div>{e}</div></div>"))
        .join("");
    let input = format!("<article><p>{OPEN}</p><h3>Previous events</h3><div class='events'>{timed}</div><p>{CLOSE}</p></article>")
        .replace("<time>June 14", "<time datetime='2024-06-14'>June 14");
    let old_copy = format!("<aside hidden><p>{}</p></aside>", ROWS[0].1);
    let text = parse(&input, "en").text;
    assert!(
        text.contains("June 14, 2024 Construction begins."),
        "{text}"
    );
    for edit in [
        input.replace("2024-06-14", "2024-06-24"),
        input.replace("2024-06-14", "2024-06-31"),
        input.replace("<article>", &format!("<article>{old_copy}")),
        input.replace(
            "</article>",
            &format!("</article><article>{timed}</article>"),
        ),
        input.replace(
            "</article>",
            &format!("<div hidden>{timed}</div></article>"),
        ),
    ] {
        assert!(
            !parse(&edit, "en")
                .text
                .contains("June 14, 2024 Construction begins."),
            "{edit}"
        );
    }
}
