use emalpha_newspaper::parse;
#[test]
fn list_between_report_paragraphs() {
    let p = "<p>The latest government report on economic activity was published on Monday.</p>"
        .repeat(4);
    let html=format!("<article><div>{p}<div><div><div><ul><li><strong>Air travel:</strong> costs rose 8.4% last month and 29.4% over the year.</li></ul><ul><li><a href='/prices'>More reports on airline pricing and travel charges.</a></li></ul></div></div></div>{p}</div></article>");
    let body = parse(&html, "en").text;
    assert!(body.contains("29.4%") && !body.contains("More reports"));
}
#[test]
fn lead_siblings_before_nested_report() {
    let a="The stock market report covers the performance of the largest companies listed on the exchange. The benchmark index rose by 3.15% over the previous month, with 19 advances and 29 declines";
    let b="The monthly index closed at 1,470.67 points and was down from the final close in October. Two of the companies in the survey closed unchanged from their prior monthly levels";
    let paragraph="<p>The largest companies listed on the exchange released their financial reports for the last quarter.</p>".repeat(15);
    let html=format!("<article><div class='entry-content'><div>{a}</div><div></div><div>{b}</div><div></div><div>{paragraph}</div></div></article>");
    let body = parse(&html, "en").text;
    assert!(body.starts_with(a) && body.contains(b));
}
