use emalpha_newspaper::parse;

#[test]
fn caption_named_columns_can_hold_the_full_story() {
    let title = "The bank raises its benchmark rate again after two years";
    let a="In its latest announcement on Wednesday, the bank raised the benchmark rate by half a percentage point to four percent.";
    let b="The bank expects the rate to remain at its current level through the end of the next financial year, according to the governor.";
    let d="Disclaimer: The information in this report should never be used to make decisions about your retirement plans.";
    let html=format!("<div class='article'><div><h5>{title}</h5></div><div class='report-caption'><div><div><img alt='{title}'><p>{a}</p><p>{b}</p></div></div></div><div>{d}</div></div>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains(a) && text.contains(b) && !text.contains(d),
        "{text}"
    );
    for negative in [
        html.replace("alt='The bank", "alt='Different bank"),
        html.replace(
            "<div class='report-caption'>",
            "<div hidden class='report-caption'>",
        ),
        html.replace(&format!("<p>{b}</p>"), ""),
    ] {
        assert!(!parse(&negative, "en").text.contains(a));
    }
}

#[test]
fn series_of_headings_stays_with_the_named_column() {
    let title = "Retail prices heading for significant changes this quarter";
    let a="The survey of retail outlets found that the cost of basic necessities has been falling steadily throughout the year.";
    let b="According to the annual study there is an increase in the number of discounted grocery products available to families.";
    let html=format!("<div class='article'><h2>{title}</h2><div class='report-caption'><div><img alt='{title}'><p><strong>Selected region</strong></p><p><strong>Northern towns</strong></p><p><strong>Summary</strong></p><p>{a}</p><p>{b}</p></div></div></div>");
    assert!(parse(&html, "en").text.contains("Selected region"));
}
