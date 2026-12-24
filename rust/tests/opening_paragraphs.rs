use emalpha_newspaper::parse;

const BODY: &str =
    "The region plans to increase the number of daily buses when the new bridge opens to traffic.";
const END: &str =
    "The first bus will leave from the station on Monday and arrive in the city in the afternoon.";

#[test]
fn public_paragraph_before_preview_can_end_mid_sentence() {
    let lead = "काली नदी पर भारत और नेपाल को जोड़ने वाले पुल का काम पूरा हो गया है। सोमवार को इस पुल के खुलने से क्षेत्र के लोगों को";
    let tail = format!("<p>{BODY}</p><p>{END}</p>").repeat(6);
    let html = format!(
        "<div><p>{lead}</p><div class=paywallBlockedContent><div>.</div>{tail}</div></div>"
    );
    assert_eq!(
        parse(&html, "hi").text,
        format!("{lead}{}", format!("\n\n{BODY}\n\n{END}").repeat(6))
    );
    assert!(!parse(&html.replacen("<p>", "<p hidden>", 1), "hi")
        .text
        .contains(lead));
}

#[test]
fn visible_description_before_first_paragraph() {
    let lead = "Движение начнётся в понедельник";
    let html = format!("<meta property='og:description' content='{lead}'><div class=current-article><p class=about-article>{lead}</p><p>{BODY}</p><p>{END}</p></div>");
    assert_eq!(
        parse(&html, "ru").text,
        format!("{lead}\n\n{BODY}\n\n{END}")
    );
    assert!(!parse(&html.replacen(lead, "Other", 1), "ru")
        .text
        .contains(lead));
}

#[test]
fn editor_splits_paragraphs_before_subheading() {
    let lead = "這家公司本周五股價大幅上漲，收盤價創下公司上市以來的最高紀錄。";
    let next = "其中約一半的漲幅出現在收盤前最後幾分鐘。";
    let html = format!("<div class=bodyContent><div><p class=md-block-paragraph>{lead}</p><p class=md-block-paragraph>{next}</p></div><div><h3>指數調整</h3><p class=md-block-paragraph>{BODY}</p><p class=md-block-paragraph>{END}</p></div></div>");
    let text = parse(&html, "zh").text;
    assert!(text.starts_with(&format!("{lead}\n\n{next}\n\n")), "{text}");
    assert!(text.ends_with(END));
    assert!(!parse(
        &html.replace("bodyContent><div>", "bodyContent><div hidden>"),
        "zh"
    )
    .text
    .contains(lead));
}

#[test]
fn editor_continues_after_the_largest_section() {
    let risk = "分析師指出競爭加劇、客戶黏性有限以及人工智慧監管是主要風險。";
    let story =
        format!("<p class=md-block-paragraph>{BODY}</p><p class=md-block-paragraph>{END}</p>")
            .repeat(3);
    let html = format!("<div class=bodyContent><div>{story}</div><div><p class=md-block-paragraph>{risk}</p></div></div>");
    let text = parse(&html, "zh").text;
    assert!(text.ends_with(&format!("{END}\n\n{risk}")), "{text}");
    for other in ["<div hidden>", "<div class=related>"] {
        assert!(!parse(
            &html.replace("</div><div>", &format!("</div>{other}")),
            "zh"
        )
        .text
        .contains(risk));
    }
}
