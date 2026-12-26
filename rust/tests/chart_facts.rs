use emalpha_newspaper::parse;
const FIRST: &str = "The report published by the institute measured changes in the past two years.";
const LAST: &str = "The committee will review its forecast again at the end of the year.";
#[test]
fn labelled_forecast_figures() {
    let data = r#"<figure><div>Forecast</div><div>Annual change</div><p><span>Growth</span><span>Trade</span></p><div><div>2026*</div><div><p><span>4.6%</span></p></div></div><div><div>2027*</div><div><p><span>3.5%</span></p></div></div><figcaption>Source: Institute</figcaption></figure>"#;
    let html = format!("<article><p>{FIRST}</p>{data}<p>{LAST}</p></article>");
    let text = parse(&html, "en").text;
    for label in [
        "Forecast",
        "Annual change",
        "2026*",
        "4.6%",
        "2027*",
        "3.5%",
    ] {
        assert_eq!(text.matches(label).count(), 1, "{text}");
    }
    assert!(!parse(&html.replace("<figure>", "<figure hidden>"), "en")
        .text
        .contains("2026*"));
}
#[test]
fn ratings_after_prose() {
    let html = format!(
        r#"<article><p>{FIRST}</p><div class="spec-list"><div class="spec-row"><span class="spec-name">Screen</span><div class="spec-bar"></div><span class="spec-score">9.2</span></div><div class="spec-row"><span class="spec-name">Camera</span><span class="spec-score">8.5</span></div></div><p>{LAST}</p></article>"#
    );
    let text = parse(&html, "en").text;
    assert!(
        text.contains("Screen 9.2") && text.contains("Camera 8.5"),
        "{text}"
    );
    assert!(!parse(
        &html.replace("class=\"spec-list\"", "class=\"spec-list\" hidden"),
        "en"
    )
    .text
    .contains("9.2"));
}
#[test]
fn quarterly_data_in_an_inline_plot() {
    let html = format!(
        r#"<article><p>{FIRST}</p><div><p>Quarterly trend</p><p>Unit: percent</p><svg><polyline points="0,0 1,1 2,2"/><g><text>7.2</text><text>7.6</text><text>8.0</text></g><g><text>25Q1</text><text>25Q2</text><text>25Q3</text></g></svg><p>Source: Institute</p></div><p>{LAST}</p></article>"#
    );
    let text = parse(&html, "en").text;
    assert!(
        text.contains("7.2 7.6 8.0") && text.contains("25Q1 25Q2 25Q3"),
        "{text}"
    );
    for bad in [
        html.replace("<svg>", "<svg aria-hidden='true'>"),
        html.replace("<div>", "<div hidden>"),
        html.replace("<g>", "<g style='display:none'>"),
    ] {
        assert!(!parse(&bad, "en").text.contains("7.2"));
    }
}
