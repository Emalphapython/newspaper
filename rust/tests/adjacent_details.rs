use emalpha_newspaper::parse;

const INTRO: &str = "The two countries have signed an agreement to expand cross-border trade and improve investment in the region.";
const NEXT: &str =
    "The comprehensive trade agreement between the two countries will enter into force next year.";

#[test]
fn equivalent_single_paragraph_wrappers_before_a_button() {
    let html = format!("<div><div class='editor text'><p>{INTRO}</p></div><div class='editor text'><p>{NEXT}</p></div><div><button>Read more</button></div></div>");
    assert_eq!(parse(&html, "en").text, format!("{INTRO}\n\n{NEXT}"));
    assert!(!parse(
        &html.replace(NEXT, &format!("<a href='/next'>{NEXT}</a>")),
        "en"
    )
    .text
    .contains(NEXT));
}

#[test]
fn numeric_highlights_can_follow_the_last_paragraph() {
    let facts = [
        "24% growth in domestic output in 2027",
        "5.4% projected growth in 2028",
        "1.8% estimated expansion in 2026",
    ];
    let html = format!("<article><div class='article-content'><div><p>{INTRO}</p><p>{NEXT}</p></p><h1>{}</h1></div></div></article>",facts.join("</h1><h1>"));
    let text = parse(&html, "en").text;
    assert!(text.ends_with(&facts.join("\n\n")), "{text}");
    assert!(!parse(&html.replace("<h1>5.4", "<h1 hidden>5.4"), "en")
        .text
        .contains("5.4%"));
}
