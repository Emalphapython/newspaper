use emalpha_newspaper::parse;
const A: &str = "The town plans to open the new library to the public by the end of the month.";
const B: &str =
    "The library will have a cafe and a large room for meetings at the back of the building.";
fn both(page: String) {
    assert_eq!(parse(&page, "en").text, format!("{A}\n\n{B}"));
}
#[test]
fn richtext_siblings_within_section() {
    both(format!("<article><section><div><div><div class=RichText><p>{A}</p></div></div><div><div class=RichText><p>{B}</p></div></div></div></section><section><div class=RichText><p>{B}</p></div></section></article>"));
}
#[test]
fn prose_in_cnt() {
    both(format!(
        "<div class=articleContainer__main><div class=cnt>{A}</div><div class=cnt>{B}</div></div>"
    ));
}
#[test]
fn text_in_builder() {
    both(format!("<div class=singleContent><section class=wpb-content-wrapper><div><div><div class=wpb_text_column><div><p>{A}</p></div></div></div></div><div><div><div class=vc_cta3-content><p>{B}</p></div></div></div></section></div>"));
}
