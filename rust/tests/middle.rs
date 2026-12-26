use emalpha_newspaper::parse;

const START: &str = "The mayor opened the first meeting of the new council.";
const END: &str = "The council will meet again at the end of the month.";

#[test]
fn pull_quotes_require_surrounding_story_prose() {
    let quote = "<aside class='pullquote'><span>The new plan will improve the lives of local residents.</span></aside>";
    let html = format!("<article><p>{START}</p>{quote}<p>{END}</p>{quote}</article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{START}\n\nThe new plan will improve the lives of local residents.\n\n{END}")
    );
    assert_eq!(parse(&format!("<article>{quote}</article>"), "en").text, "");
    assert_eq!(
        parse(
            &format!("<article><aside class='pullquote'><p>{START}</p></aside></article>"),
            "en"
        )
        .text,
        ""
    );
}

#[test]
fn linked_roundup_item_can_emphasize_inside_anchor() {
    let item = "<p>13. <a href='/story'><strong>The vote to reopen local schools</strong>.</a></p>";
    let html = format!("<article><p>{START}</p>{item}<p>{END}</p>{item}</article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{START}\n\n13. The vote to reopen local schools.\n\n{END}")
    );
    assert_eq!(parse(item, "en").text, "");
}
