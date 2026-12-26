use emalpha_newspaper::parse;
fn check(start: &str, wrap: &str) {
    let block = |s: &str| {
        format!("<div {wrap}><div><div><div><div><p>{s} The city council decided to expand the housing program after reviewing the numbers.</p></div></div></div></div></div>")
    };
    let text = parse(
        &format!(
            "{start}{}<div><a href='/ad'>Sponsored links</a></div>{}</div>",
            block("First."),
            block("Second.")
        ),
        "en",
    )
    .text;
    assert!(
        text.contains("First.") && text.contains("Second.") && !text.contains("Sponsored"),
        "{text}"
    );
}
#[test]
fn rich_text_stack() {
    check("<article><div>", "data-block='text'")
}
#[test]
fn photo_story_cards() {
    check(
        "<div class='arr-story-grid arr--photo-story-template-wrapper'>",
        "data-test-id='text'",
    )
}
#[test]
fn landing_article_sections() {
    check(
        "<div class='landing-page__zone'>",
        "class='block_block_mini_article'",
    )
}
