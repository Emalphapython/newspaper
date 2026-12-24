use emalpha_newspaper::parse;
const LEAD: &str =
    "The city council is planning a new rail link between the city centre and the airport.";
const BODY: &str = "The budget for the project was adopted on Tuesday after months of discussions with local residents.";

#[test]
fn headline_lead_in_the_article_header_precedes_the_public_preview() {
    let html = format!("<article><div class='article__header'><div class='headline'><h1>The airport plan</h1><p class='headline__lead'>{LEAD}</p></div></div>
        <div class='article__grid'><div class='article__content'><div><p>{BODY}</p><p>{BODY}</p></div><div class='subscribe'>Subscribe to continue reading.</div></div></div></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{LEAD}\n\n{BODY}\n\n{BODY}")
    );
}

#[test]
fn a_newsletter_chapter_inside_a_table_is_prose() {
    let html = format!("<main><table><tr><td><div class='content newsletter-content'><p class='chapter-paragraph'>{LEAD}</p><p class='chapter-paragraph'>{BODY}</p></div></td></tr></table></main>");
    assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{BODY}"));
    assert!(parse(&html.replace("chapter-paragraph", "signup"), "en")
        .text
        .is_empty());
}
