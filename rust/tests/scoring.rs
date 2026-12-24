use emalpha_newspaper::parse;

#[test]
fn preserves_a_wrapped_lead_before_the_main_body() {
    let lead = "The board voted to approve the plans for the new library on Monday.";
    let first = "The mayor said the new branch would provide a place for children to read and learn after school.";
    let second =
        "The plan includes study rooms and a quiet area for visitors who need a place to work.";
    let third = "The library will also offer classes to help adults improve their computer skills.";
    let unrelated = "The editor has selected some of the latest reports for readers who want to find out what else happened.";
    let html = format!(
        "<main><div><p>{lead}</p></div><div><p>{first}</p><p>{second}</p><p>{third}</p></div><div><p>{unrelated}</p></div></main>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{lead}\n\n{first}\n\n{second}\n\n{third}")
    );
}

#[test]
fn preserves_a_short_label_between_story_paragraphs() {
    let first = "The new library will open on Monday, the city council said in a statement.";
    let second = "The city will set up temporary signs to help residents to find the entrance.";
    let html = format!("<article><p>{first}</p><h2>Opening</h2><p>{second}</p></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{first}\n\nOpening\n\n{second}")
    );
}

#[test]
fn skips_a_preceding_independent_article() {
    let first = "The bank has decided to change the rate at the end of the month.";
    let second = "A new governor of the bank will be appointed in the coming weeks.";
    let html = format!(
        "<main><article><p>An earlier story about a completely different event in the city.</p></article><article><p>{first}</p><p>{second}</p></article></main>"
    );
    assert_eq!(parse(&html, "en").text, format!("{first}\n\n{second}"));
}
