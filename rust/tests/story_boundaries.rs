use emalpha_newspaper::parse;

#[test]
fn selects_one_article_when_several_share_main() {
    let first = "The board voted to approve the plans for the new library on Monday.";
    let second = "The team trained for the next match in the city on Monday.";
    let third = "The school prepared for the first day of class on Monday.";
    let html = format!(
        "<main><article><p>{first}</p></article><article><p>{second}</p></article>\
        <article><p>{third}</p></article></main>"
    );
    assert_eq!(parse(&html, "en").text, first);
}

#[test]
fn retains_a_paragraph_deep_inside_the_winning_article() {
    let first = "The board voted to approve the plans for the new library on Monday, after it reviewed the plans with the mayor and heard from the people who live in the city.";
    let second = "The library will offer classes in the summer.";
    let html = format!(
        "<article><p>{first}</p><div><div><div><div><p>{second}</p></div></div></div></div></article>"
    );
    assert_eq!(parse(&html, "en").text, format!("{first}\n\n{second}"));
}

#[test]
fn retains_an_article_lead_when_a_deep_wrapper_wins() {
    let lead = "The new library opened today.";
    let body = "The board voted to approve the plans for the new library on Monday, after it reviewed the plans with the mayor and heard from the people who live in the city.";
    let html = format!(
        "<article><p>{lead}</p><div><div><div><div><p>{body}</p></div></div></div></div></article>"
    );
    assert_eq!(parse(&html, "en").text, format!("{lead}\n\n{body}"));
}
