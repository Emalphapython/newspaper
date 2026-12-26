use emalpha_newspaper::{inspect, parse};

#[test]
fn indentation_does_not_turn_linked_headings_into_reporting() {
    for (lang, labels) in [
        ("ar", ["تقارير مصرية", "أخبار عالمية", "أسعار وأسواق"]),
        ("en", ["Economy", "World news", "Markets"]),
        ("ja", ["国内ニュース", "国際ニュース", "市場情報"]),
    ] {
        for space in ["", "\n                    ", "\t".repeat(48).as_str()] {
            let menu = labels
                .iter()
                .enumerate()
                .map(|(i, label)| {
                    format!("<h2>{space}<a href='/section/{i}'>{label}</a>{space}</h2>")
                })
                .collect::<String>();
            let text = parse(&format!("<main>{menu}</main>"), lang).text;
            assert!(text.is_empty(), "{lang} {text}");
        }
    }
}

#[test]
fn a_gallery_credit_alone_leaves_the_article_retryable() {
    let link = "<link rel='alternate' type='application/json' href='/wp-json/wp/v2/posts/192'>";
    for (lang, label, source) in [
        (
            "cs",
            "Ilustrační foto",
            "Zdroj: Národní tisková agentura a.s.",
        ),
        ("en", "File photo", "Credit: International News Agency Ltd."),
    ] {
        let html = format!("{link}<main><figure><img alt='{label}'><figcaption><span>{label}</span><span>|</span><span class='image-source'> {source}</span></figcaption></figure></main>");
        let result = inspect(&html, "https://example.org/story", lang);
        assert!(result.article.text.is_empty(), "{}", result.article.text);
        assert_eq!(
            result.links,
            ["https://example.org/wp-json/wp/v2/posts/192"]
        );
    }
}

#[test]
fn keep_short_reporting_and_meaningful_caption_text() {
    let report = "Rates fell to 4%.";
    let credit = "<figure><img alt='File photo'><figcaption>File photo| <span class='image-source'>Credit: International News Agency Ltd.</span></figcaption></figure>";
    let html = format!("<article>{credit}<p>{report}</p></article>");
    assert!(parse(&html, "en").text.contains(report));
    let caption = credit.replace("File photo", report);
    assert!(parse(&caption, "en").text.contains(report));
    let quoted = "<article><p>File photo| Credit: Agency</p></article>";
    assert_eq!(parse(quoted, "en").text, "File photo| Credit: Agency");
}

#[test]
fn slideshow_controls_cannot_replace_an_empty_story() {
    let headlines = [
        "The central bank approved an emergency rate cut on Tuesday",
        "The results show weaker demand across three regions",
        "The national team announced a new coach this morning",
    ];
    let controls = headlines
        .iter()
        .enumerate()
        .map(|(i, title)| format!("<div onclick='selectSlide({i})'><h3>{title}</h3></div>"))
        .collect::<String>();
    let menu = format!("<main>{controls}</main>");
    assert!(parse(&menu, "en").text.is_empty());
    let report = "The central bank lowered its policy rate by two percentage points on Thursday.";
    let story = format!("<article><p>{report}</p>{controls}</article>");
    assert_eq!(parse(&story, "en").text, report);
    for action in ["recordClick", "landslide", "selectSlideDetails"] {
        let plain = menu.replace("selectSlide", action);
        assert!(parse(&plain, "en").text.contains(headlines[0]), "{action}");
    }
    let with_prose = menu.replace("</div>", &format!("<p>{report}</p></div>"));
    let text = parse(&with_prose, "en").text;
    assert!(text.contains(headlines[0]) && text.contains(report));
}
