use emalpha_newspaper::parse;

#[test]
fn short_interview_paragraphs_in_story() {
    let lead = "The city council agreed on a time for the opening of the new library.";
    let tail = "The schedule will be available at the entrance to the building on Monday.";
    let closing = "The staff will be there to assist residents and answer their questions.";
    let body = format!("<article><div class=c-cuerpo><div class=paragraph>{lead}</div><div class=paragraph><b><span>At what time?</span></b></div><div class=paragraph>At noon.</div><div class=paragraph><a href='/'>Read more</a></div><div class=paragraph>{tail}</div><div class=paragraph>{closing}</div><div class=paragraph>Staff Reporter</div></div></article>");
    assert_eq!(
        parse(&body, "en").text,
        format!("{lead}\n\nAt what time?\n\nAt noon.\n\n{tail}\n\n{closing}")
    );
}
