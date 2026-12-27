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
        "You have permission to edit this article.",
        "Sign up for our daily newsletter.",
        "Sign up for our free newsletter.",
        "Sign up to receive our free daily newsletter.",
        "Get our weekly newsletter.",
        "Join our newsletter!",
        "Subscribe now!",
        "Sign up to our daily newsletter.",
        "Subscribe to our newsletters.",
        "Sign up for our newsletter to get the latest news delivered to your inbox.",
        "Subscribe to receive these updates in your inbox every morning.",
        "Note: You will be signed up automatically after adding email.",
        "This is not investment advice.",
        "Disclaimer: For informational purposes only.",
        "This article is for informational purposes only.",
        "This material does not constitute investment advice.",
        "Nothing in this article constitutes investment advice.",
        "Disclaimer: The views expressed here are those of the author.",
        "Disclaimer: The content is intended for informational purposes only and should not be considered investment advice.",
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
fn standalone_notices_do_not_depend_on_the_scraper_language_setting() {
    for (notice, story) in [
        (
            "メールマガジンに登録する",
            "政府は来年の成長率を２％と予測した。",
        ),
        (
            "뉴스레터를 구독하세요.",
            "한국은행은 기준금리를 3%로 동결했다.",
        ),
        (
            "Suscríbete a nuestro boletín.",
            "El banco central mantuvo el tipo en el 3%.",
        ),
        (
            "Abonnez-vous à notre newsletter.",
            "Le taux directeur reste à 3 %.",
        ),
        ("本文仅供参考，不构成投资建议。", "央行宣布维持利率不变。"),
        ("订阅我们的免费电子报！", "银行决定维持利率不变。"),
        (
            "Assine nossa newsletter.",
            "O banco manteve a taxa básica em 3%.",
        ),
        (
            "Não constitui recomendação de investimento.",
            "A ação subiu mais de 4%.",
        ),
        (
            "No constituye asesoramiento financiero.",
            "La bolsa cerró con una caída del 3%.",
        ),
        (
            "금융상품에 대한 투자 조언을 구성하지 않습니다.",
            "정부는 세율을 6%로 낮췄다.",
        ),
        (
            "金融商品の売買を推奨するものではありません。",
            "日本株は３％上昇した。",
        ),
    ] {
        let page =
            |message: &str| parse(&format!("<article><p>{message}</p></article>"), "en").text;
        assert!(page(notice).is_empty(), "{notice}");
        for message in [
            format!("{notice} {story}"),
            format!("{story}</p><p>{notice}"),
            format!("{notice}</p><p>{story}"),
        ] {
            assert!(page(&message).contains(story), "{message}");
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
        "This article is for informational purposes only. Shares fell 7.64%.",
        "Subscribe to our free newsletter was the slogan banned by the regulator.",
        "The central bank said this material does not constitute investment advice.",
        "Subscribe now! The ministry withdrew this call after the audit.",
        "The views expressed here are those of the author. The bank may close.",
    ] {
        assert_eq!(
            parse(&format!("<article><p>{line}</p></article>"), "en").text,
            line
        );
    }
}

#[test]
fn a_linked_newsletter_name_can_be_the_subject_of_a_report() {
    for (subject, report) in [
        (
            "Subscribe to our free newsletter",
            "was the slogan banned by the regulator.",
        ),
        (
            "Abonnieren Sie unsere IT-Newsletter",
            "war der vom Gericht untersagte Werbespruch.",
        ),
    ] {
        let page = format!("<article><p><a href='/ruling'>{subject}</a> {report}</p></article>");
        assert_eq!(parse(&page, "en").text, format!("{subject} {report}"));
    }
}

#[test]
fn consecutive_notices_leave_a_retry_until_one_fact_is_present() {
    let url = "https://news.example/item/1";
    let link = "<link rel='alternate' type='application/json' href='/wp-json/wp/v2/posts/1'>";
    let story = "The bank cut rates to 5%.";
    let render = |fact: &str| {
        emalpha_newspaper::inspect(
            &format!("{link}<article><p>Sign up for our free newsletter.</p>{fact}<p>This is not investment advice.</p></article>"),
            url, "en",
        )
    };
    let empty = render("");
    assert!(empty.article.text.is_empty());
    assert_eq!(empty.links, ["https://news.example/wp-json/wp/v2/posts/1"]);
    let full = render(&format!("<p>{story}</p>"));
    assert!(full.article.text.contains(story));
    assert!(full.links.is_empty());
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
