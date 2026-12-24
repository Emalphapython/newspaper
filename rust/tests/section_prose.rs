use emalpha_newspaper::parse;
#[test]
fn consecutive_prose_sections_keep_short_questions() {
    let a="The housing market is changing as the country shifts toward building homes for those with lower incomes.";
    let b="The government has said that it will support the families in the area who need help with the cost of a new home.";
    let html=format!("<main><section class='content-section'><p>{a}</p><p>{a}</p><p>{a}</p><ul><li>Financing: Has equity changed?</li></ul></section><section class='content-section'>{}</section></main>",format!("<p>{b}</p>").repeat(6));
    assert!(parse(&html, "en")
        .text
        .contains("Financing: Has equity changed?"));
}
