use emalpha_newspaper::parse;
const INTRO: &str =
    "The country has secured a new round of funding after years of difficult negotiations.";
const END: &str =
    "The minister said that the work on the first projects would begin before the end of the year.";
const POST: &str = "The negotiations began last year in Washington with representatives from the national government.";
#[test]
fn social_quote_inside_article() {
    let html=format!("<article><div class='article-body'><p>{INTRO}</p><div class='social-embed'><blockquote class='twitter-tweet'><p>{POST}</p>— Official <a href='https://x.com/source/status/2'>May 2026</a></blockquote></div><p>{END}</p></div></article>");
    assert_eq!(parse(&html, "en").text.matches(POST).count(), 1);
    assert!(!parse(&html.replace("twitter-tweet", "share"), "en")
        .text
        .contains(POST));
}
#[test]
fn named_source_immediately_after_quotation() {
    let html=format!("<article><div><p>{INTRO}</p><div><blockquote>{POST}</blockquote><span class='Quote_attribution__abc'> <!-- --> Professor Hill said.</span></div><p>{END}</p></div></article>");
    assert_eq!(
        parse(&html, "en")
            .text
            .matches("Professor Hill said.")
            .count(),
        1
    );
    assert!(!parse(&html.replace("<span", "<span hidden"), "en")
        .text
        .contains("Professor Hill said."));
}
