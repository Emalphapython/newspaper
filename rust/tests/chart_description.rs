use emalpha_newspaper::parse;

#[test]
fn referenced_chart_description_supports_deeply_nested_story_content() {
    let intro =
        "The business survey tracked industry investments in technology over the last year.";
    let end = "Most respondents plan to increase their spending over the coming months.";
    let note = "The chart shows that adoption rose from 12.9% of companies in the transport sector to 51.1% of those in the publishing sector over the course of a year.";
    let chart = format!("<div><div><div><div><img aria-describedby='source data'><p class='sr-only' id='data'>{note}</p></div></div></div></div>");
    let html = format!("<article><p>{intro}</p>{chart}<p>{end}</p></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{intro}\n\n{note}\n\n{end}")
    );
    assert!(parse(&chart, "en").text.is_empty());
    for attr in ["hidden", "aria-hidden='true'"] {
        let hidden = html.replacen("<div>", &format!("<div {attr}>"), 1);
        let hidden_image = html.replace("<img ", &format!("<img {attr} "));
        assert_eq!(parse(&hidden_image, "en").text, format!("{intro}\n\n{end}"));
        assert_eq!(parse(&hidden, "en").text, format!("{intro}\n\n{end}"));
    }
    assert_eq!(
        parse(&html.replace("source data", "other"), "en").text,
        format!("{intro}\n\n{end}")
    );
}
