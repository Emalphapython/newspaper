use emalpha_newspaper::parse;
const START:&str="The residents of our district have voted in the latest national election for their local representative.";
const END:&str="The people of this region have been waiting for a decision on the local hospital project for many years.";
const FACT: &str =
    "A resident and her eight-year-old son waiting at the polling station on Friday.";
fn body(middle: &str) -> String {
    parse(&format!("<article><div data-article-body='true' class='blog-body-content'><p>{START}</p>{middle}<p>{END}</p></div></article>"),"en").text
}
#[test]
fn corroborated_picture_text() {
    let photo = format!("<div><img alt='{FACT}'><p class='report-story-caption'>{FACT}</p></div>");
    assert_eq!(body(&photo), format!("{START}\n\n{FACT}\n\n{END}"));
    for bad in [
        photo.replace("<img", "<img hidden"),
        photo.replace("<p ", "<p hidden "),
        photo.replacen(FACT, "Different picture", 1),
    ] {
        assert!(!body(&bad).contains(FACT));
    }
}
#[test]
fn recommendation_card_with_links() {
    let link = format!("<a href='/other'><p><strong>{FACT}</strong><span>{END}</span></p></a>");
    let card=format!("<div id='BlogMoreStoriesCard-123'><div>More Reading</div><div>{link}{link}{link}</div></div>");
    assert_eq!(body(&card), format!("{START}\n\n{END}"));
}
#[test]
fn attributed_quote_with_two_paragraphs() {
    let quote=format!("<div class='contents'><div><blockquote class='twitter-tweet'><div><p>{FACT}</p><p>— Journalist (@source) <a href='https://x.com/source/status/123'>May 2026</a></p></div></blockquote></div></div>");
    let actual = body(&quote);
    assert!(
        actual.contains(FACT) && actual.contains("Journalist"),
        "{actual}"
    );
    assert_eq!(actual.matches(FACT).count(), 1);
    for bad in [
        quote.replace("x.com", "unrelated.example"),
        quote.replace("<a href", "<a hidden href"),
        quote.replace("<blockquote", "<blockquote hidden"),
        quote.replace("twitter-tweet", "related"),
        quote.replace("<p>", "<p hidden>"),
    ] {
        assert!(!body(&bad).contains(FACT));
    }
}
