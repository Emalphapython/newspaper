use emalpha_newspaper::parse;
const INTRO:&str="The board decided to raise the cost of borrowing by two percentage points at its meeting today. This was a surprising move as the majority of analysts expected no change.";
const BODY:&str="The new rates will come into effect at the end of the month, according to a statement from the bank.";
const END:&str="The finance minister said that the government would discuss the decision with the central bank.";
#[test]
fn narrative_heading_inside_body() {
    let page=format!("<h1>Bank announces rate decision</h1><div itemprop='articleBody'><h1><span>{INTRO}</span></h1><p>{BODY}</p><p>{END}</p></div>");
    let t = parse(&page, "en").text;
    assert_eq!(t, format!("{INTRO}\n\n{BODY}\n\n{END}"));
    assert!(!parse(&page.replace("<span>", "<span hidden>"), "en")
        .text
        .contains(INTRO));
}
#[test]
fn emphasized_secondary_heading() {
    let page=format!("<meta property='og:description' content='{BODY}'><h1>Rate decision</h1><p class='h4'><em>{INTRO}</em></p><article><p>{BODY}</p><p>{END}</p></article>");
    let t = parse(&page, "en").text;
    assert_eq!(t, format!("{INTRO}\n\n{BODY}\n\n{END}"));
}
