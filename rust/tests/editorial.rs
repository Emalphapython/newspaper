use emalpha_newspaper::parse;
const A: &str = "The new city library will be open before the end of next year.";
const B: &str = "The old city library will remain open until the new site has opened on the other side of town.";
#[test]
fn split_editorial_content() {
    let h=format!("<article><div class=arabiana-article-content><div><div><p>{A}</p></div></div><div><div><p>{B}</p></div></div></div></article>");
    assert_eq!(parse(&h, "en").text, format!("{A}\n\n{B}"));
}
#[test]
fn ignore_seo_summary() {
    let h = format!(
        "<article><p>{A}</p></article><section class=echo_seo_text><p>{B}</p><p>{B}</p></section>"
    );
    assert_eq!(parse(&h, "en").text, A);
}
