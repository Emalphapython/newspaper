use emalpha_newspaper::parse;
const A:&str="The president announced today that all banks will merge their existing branches to improve services for customers.";
const B:&str="The announcement is part of a new policy to improve the stability and profitability of the financial system.";
const C:&str="This is a reader comment with an unrelated opinion about the government's new policy on rural development.";
#[test]
fn article_in_mail_form() {
    let html=format!("<form method=post><textarea>Copy to a friend</textarea><div id=articleText><div><p>{A}</p><p>{B}</p></div></div><p>{C}</p></form>");
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}
#[test]
fn wordpress_story_in_comments_wrapper() {
    let html=format!("<div class=wp-block-comments><p>{C}</p><div><div class='wp-block-post-content entry-content'><p>{A}</p><p>{B}</p></div></div><p>{C}</p></div>");
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
    assert!(
        !parse(&html.replace("wp-block-post-content", "comment-body"), "en")
            .text
            .contains(A)
    );
}
