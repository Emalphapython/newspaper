use emalpha_newspaper::parse;
const A:&str="<p>The local government voted to sell its site for one million dollars to local housing developers on Tuesday morning.</p><p>The proceeds will be invested in a large training facility for young doctors in the northern district.</p>";
const B:&str="In August 2007 the council agreed to sell the land in the city centre for the construction of new housing";
fn has(s: String) {
    assert!(parse(&s, "en").text.contains(B));
}
#[test]
fn direct() {
    has(format!("<div>{A}<p><b>Budget</b></p>{B}.<br>{A}</div>"));
}
#[test]
fn linked() {
    has(format!("<div>{A}<p><a href='/story'>{B}.</a></p>{A}</div>"));
}
#[test]
fn quoted() {
    has(format!(
        "<div>{A}<div><div><blockquote><div>{B}</div></blockquote></div></div>{A}</div>"
    ));
}
#[test]
fn intro() {
    has(format!("<div class='publication_text'><p><strong>{B}</strong></p></div><div class='publication_text publication_body'>{A}{A}</div>"));
}
#[test]
fn unrelated() {
    assert!(!parse(
        &format!("<div>{A}<p><a href='/story'>Read more about {B}.</a></p>{A}</div>"),
        "en"
    )
    .text
    .contains(B));
}
