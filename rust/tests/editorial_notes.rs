use emalpha_newspaper::parse;
const A: &str = "The town plans to open the new library to the public by the end of the month.";
const B: &str =
    "The library will have a cafe and a large room for meetings at the back of the building.";
#[test]
fn named_header_lead() {
    let h=format!("<article><header><p class='story__lead'>The library opens on January 7</p></header><div class=prose><p>{A}</p><p>{B}</p></div></article>");
    assert!(parse(&h, "en").text.contains("January 7"));
}
#[test]
fn editorial_contact_note() {
    let h=format!("<article><div><p>{A}</p><p>{B}</p><footer class='txt-note'>Contact the city librarian for help with a book request: <a href='mailto:library@example.org'>library@example.org</a> - 555 1234</footer></div></article><footer class=txt-note>Contact our newspaper advertising team <a href='mailto:ads@example.org'>ads@example.org</a> - 555 5678</footer>");
    let v = parse(&h, "en").text;
    assert!(v.contains("555 1234") && !v.contains("555 5678"), "{v}");
}
#[test]
fn timeline_of_linked_dates() {
    let h=format!("<article><section><p>{A}</p><ul><li>2014 — The first idea for building a new library is put to the city council.</li><li><a href='/y'>2014</a> <a href='/d'>December 20</a> — <a href='/e'>day of silence</a></li><li>2015 — The council agrees that the town needs another public library and approves the plan.</li></ul><p>{B}</p></section></article>");
    assert!(parse(&h, "en").text.contains("day of silence"));
}
#[test]
fn prose_across_text_frames() {
    let h=format!("<article><div class='news-text-wrap text'><p>{A}</p><p>{B}</p></div><div class='frame frame-type-textmedia'></div><div class='frame frame-type-text'><div><div>{}</div></div></div></article>","<p>The board announced a new schedule for all the branches in town.</p>".repeat(10));
    let v = parse(&h, "en").text;
    assert!(v.contains(A) && v.contains("schedule"), "{v}");
}
