use emalpha_newspaper::parse;

const REPORT: &str = "The central bank raised its policy rate to six percent on Friday after inflation climbed for three consecutive months.";

#[test]
fn isolated_widgets_do_not_count_as_reporting() {
    for widget in [
        "Listen to the latest songs , only on JioSaavn.com",
        "Listen to the latest songs, only on Music.example",
        "Note: You will be signed up automatically after adding email",
        "{{weatherDataItem.maxTemperature | decimalNumber:null:'floor'}}°C",
        "{{forecast.low}} °F",
        "התנתקות<br>האם אתה רוצה להתנתק?",
        "האם אתה רוצה להתנתק?",
    ] {
        let empty = format!("<article><p>{widget}</p></article>");
        assert!(parse(&empty, "").text.is_empty(), "{widget}");
        let story = format!("<article><p>{widget}</p><p>{REPORT}</p></article>");
        assert_eq!(parse(&story, "").text, REPORT, "{widget}");
    }
}

#[test]
fn inline_references_and_actual_temperatures_are_reporting() {
    for text in [
        "The forecast has been revised to 34°C as the heat wave spreads eastward.",
        "The alert used {{forecast.low}} °F instead of the actual temperature.",
        "Listen to the latest songs, only on Music.example was the slogan the regulator banned.",
        "The login screen asked האם אתה רוצה להתנתק? before closing the session.",
        "Note: You will be signed up automatically after adding email was the warning on the disputed consent form.",
    ] {
        let story = format!("<article><p>{text}</p><p>{REPORT}</p></article>");
        assert!(parse(&story, "").text.contains(text), "{text}");
    }
}

#[test]
fn javascript_headline_tables_are_not_article_data() {
    let table = "<table><thead><tr><th>Time</th><th data-name='News'>Latest stories</th></tr></thead>
        <tbody><tr><td>06:13</td><td><span class='href' data-nid='23'>Unrelated airport closure</span></td></tr>
        <tr><td>06:10</td><td><span class='href' data-nid='24'>City opens new library</span></td></tr></tbody></table>";
    let page = format!("<article><p>{REPORT}</p>{table}</article>");
    assert_eq!(parse(&page, "en").text, REPORT);
    assert!(parse(table, "en").text.is_empty());
    for data in [
        page.replace("data-name='News'", "data-name='Event'"),
        page.replace("class='href'", "class='value'"),
        page.replace("data-nid='24'", "data-value='24'"),
    ] {
        assert!(parse(&data, "en").text.contains("City opens new library"));
    }
}

#[test]
fn hidden_gallery_titles_do_not_displace_the_report() {
    let unrelated = "Experts have presented their latest monthly review of households and businesses in the region.";
    let slides = format!("<div class='swiper-slide'><figure><img src='/photo'></figure><div class='content d-none'><p class='swipe-title'>{unrelated}</p></div></div>").repeat(6);
    let page = format!(
        "<main><div><p>{REPORT}</p></div><div class='swiper-wrapper'>{slides}</div></main>"
    );
    assert_eq!(parse(&page, "en").text, REPORT);
    for other in [
        page.replace("d-none", "d-none d-md-block"),
        page.replace("swiper-slide", "news"),
        page.replace("swipe-title", "article-text"),
        page.replace("swipe-title", "subtitle"),
        page.replace("figure", "div"),
    ] {
        assert!(parse(&other, "en").text.contains(unrelated), "{other}");
    }
}

#[test]
fn a_notice_alone_leaves_a_retry_but_never_vetoes_a_report() {
    let url = "https://publisher.example/markets/7";
    let link = "<link rel='alternate' type='application/json' href='/wp-json/wp/v2/posts/7'>";
    for notice in [
        "Sign up for our daily newsletter.",
        "Subscribe to receive these updates in your inbox every morning.",
        "Note: You will be signed up automatically after adding email.",
        "This is not investment advice.",
        "This information does not constitute investment advice.",
        "Disclaimer: This article is for informational purposes only and does not constitute investment advice.",
        "Disclaimer: All information provided is for educational purposes only. This does not constitute financial advice.",
    ] {
        let shell = format!("{link}<article><p>{notice}</p></article>");
        let empty = emalpha_newspaper::inspect(&shell, url, "en");
        assert!(empty.article.text.is_empty(), "{notice}");
        assert_eq!(empty.links, ["https://publisher.example/wp-json/wp/v2/posts/7"]);
        for story in [
            format!("<p>{notice}</p><p>{REPORT}</p>"),
            format!("<p>{REPORT}</p><p>{notice}</p>"),
            format!("<p>{notice} {REPORT}</p>"),
        ] {
            let full = emalpha_newspaper::inspect(&format!("{link}<article>{story}</article>"), url, "en");
            assert!(full.article.text.contains(REPORT), "{story}");
            assert!(full.links.is_empty());
        }
    }
}

#[test]
fn a_report_about_a_notice_is_still_news() {
    for line in [
        "Sign up for our daily newsletter was the phrase at issue in the trial.",
        "This is not investment advice, the finance minister told the committee.",
        "Disclaimer: The company withdrew its earnings forecast on Tuesday.",
        "This is not investment advice. The regulator rejected the disclaimer.",
        "The campaign to sign up for our daily newsletter reached one million readers.",
    ] {
        assert_eq!(
            parse(&format!("<article><p>{line}</p></article>"), "en").text,
            line
        );
    }
}

#[test]
fn spinner_only_leaves_retry_available_in_every_language() {
    const URL: &str = "https://news.example/report/7";
    let api = "<link rel='alternate' type='application/json' href='/wp-json/wp/v2/posts/7'>";
    for (language, label) in [
        ("ar", "جاري تحميل بيانات السهم (QNBE)..."),
        ("en", "Loading current share prices for QNBE..."),
        ("ja", "現在、最新の株価を読み込んでいます…"),
        ("ur", "اسٹاک کا ڈیٹا لوڈ ہو رہا ہے..."),
    ] {
        let widget = format!("<div><div class='panel-state-spinner'></div><h3>{label}</h3></div>");
        let page = format!("{api}<main><div>{widget}</div></main>");
        let parsed = emalpha_newspaper::inspect(&page, URL, language);
        assert!(parsed.article.text.is_empty(), "{label}");
        assert_eq!(parsed.links, ["https://news.example/wp-json/wp/v2/posts/7"]);
        let news = format!("{api}<main>{widget}<article><p>{REPORT}</p></article></main>");
        let full = emalpha_newspaper::inspect(&news, URL, language);
        assert!(
            full.article.text.contains(REPORT),
            "{language} {:?}",
            full.article.text
        );
        assert!(full.links.is_empty());
    }
}

#[test]
fn an_ellipsis_or_a_spinner_elsewhere_is_not_a_loading_screen() {
    let story = "The board voted to raise its offer to $21 a share...";
    let bare = format!("<main><div><h3>{story}</h3></div></main>");
    for input in [
        bare.clone(),
        format!("<aside><div class='spinner'></div></aside>{bare}"),
        bare.replace("<h3>", "<div class='spinner'></div><h3>"),
        format!(
            "<main><article><div class='player-spinner'></div><h3>{story}</h3></article></main>"
        ),
        format!(
            "<main><article><div class='loading-spinner'></div><h3>{story}</h3></article></main>"
        ),
        bare.replace("<h3>", "<div class='spinner' hidden></div><h3>"),
        bare.replace("<h3>", "<div class='spinner'></div><p>")
            .replace("</h3>", "</p>"),
        bare.replace("<h3>", "<div class='spinner'></div><h3>")
            .replace("...", "."),
    ] {
        let text = parse(&input, "en").text;
        assert_eq!(
            text,
            if input.contains("...") {
                story.to_string()
            } else {
                story.replace("...", ".")
            }
        );
    }
}
