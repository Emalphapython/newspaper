use emalpha_newspaper::parse;

const NEWS: &str = "The council released a report on the cost of food in the region today.";
const LAST: &str = "The new rates will take effect on the first day of the month.";

#[test]
fn numeric_table_cells_after_scored_rows() {
    let p=format!("<article><p>{NEWS}</p><table><tr><td><p>Consumer prices</p></td><td><p>10</p></td></tr><tr><td><p>Rice</p></td><td><p>4.90</p></td></tr><tr hidden><td><p>Hidden</p></td></tr></table><p>X</p></article>");
    assert_eq!(
        parse(&p, "en").text,
        format!("{NEWS}\n\nConsumer prices\n\n10\n\nRice\n\n4.90")
    );
}
#[test]
fn list_inside_story_despite_deep_wrappers() {
    let item = "Applicants must save at least $240 to receive a subsidy of $3,500.";
    let p=format!("<article><div><p>{NEWS}</p><ul><li><div><div><p>{item}</p></div></div></li></ul><p>{LAST}</p></div></article>");
    assert!(parse(&p, "en").text.contains(item));
}
#[test]
fn related_list_cannot_supplement_body() {
    let item = "Applicants must save at least $240 to receive a subsidy of $3,500.";
    let p=format!("<article><div><p>{NEWS}</p><ul class='related'><li><div><div><p>{item}</p></div></div></li></ul><p>{LAST}</p></div></article>");
    assert_eq!(parse(&p, "en").text, format!("{NEWS}\n\n{LAST}"));
}
