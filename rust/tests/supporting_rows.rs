use emalpha_newspaper::parse;

#[test]
fn labelled_bars_under_a_bold_figure_heading() {
    let bars = "<figure><strong>Trade</strong></p><p>Yearly change</p><div><div><strong>Imports</strong> — +4</p><div></div></div><div><strong>Exports</strong> — +8</p><div>North: 3%<div></div><p>South: 5%</p></div></div><div hidden><strong>Draft</strong> — +99</div></div><figcaption>Source: Census</figcaption></figure>";
    let page = format!("<article><p>The department published a report on the growth of international trade last month.</p>{bars}<p>The figures will be revised when the full year of data is available.</p></article>");
    let text = parse(&page, "en").text;
    assert!(text.contains("Imports — +4\n\nExports — +8"), "{text}");
    assert!(
        text.contains("Trade\n\n") && text.contains("South: 5%"),
        "{text}"
    );
    assert!(!text.contains("Draft"));
    assert!(parse(bars, "en").text.is_empty());
}

#[test]
fn adjacent_article_columns_keep_low_stopword_paragraphs() {
    let first =
        "The committee met at the beginning of the week to discuss the plans for the new station."
            .repeat(3);
    let detail = "Railway engineers presented preliminary designs incorporating wider platforms, additional seating, improved lighting and bicycle storage.";
    let end = "<p>The board will make its decision on the project at the end of the year when the results of the survey are available.</p>".repeat(7);
    let page = format!("<div><div class=articleText><p>{first}</p><p>{detail}</p><h3>Next steps</h3><p>The city has invited comments from the public on the proposals for the site.</p></div><div class=articleText>{end}</div></div>");
    let text = parse(&page, "en").text;
    assert!(text.contains(detail), "{text}");
    assert!(!parse(&page.replacen("articleText", "sidebar", 1), "en")
        .text
        .contains(detail));
}
