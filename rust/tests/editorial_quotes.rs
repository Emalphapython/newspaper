use emalpha_newspaper::parse;
const INTRO: &str =
    "The country has secured a new round of funding after years of difficult negotiations.";
const END: &str =
    "The minister said that the work on the first projects would begin before the end of the year.";
#[test]
fn attributed_opening() {
    let page=format!("<article><div class='free-body content-body'><blockquote class='wp-block-quote is-style-default'><p>Elég volt </p></blockquote><p>– {INTRO}</p><p>{END}</p></div></article>");
    assert!(parse(&page, "en").text.starts_with("Elég volt"));
}
#[test]
fn quoted_statement_beyond_the_scoring_depth() {
    let quote =
        "“The loan will cover the full cost of the first three schools,” the minister said.";
    let page = format!(
        "<div><p>{INTRO}</p><div><div><div><p>{quote}</p></div></div></div><p>{END}</p></div>"
    );
    assert_eq!(
        parse(&page, "en").text,
        format!("{INTRO}\n\n{quote}\n\n{END}")
    );
    let ad = page.replace("<div><div><div>", "<div class='ad'><div><div>");
    assert_eq!(
        parse(&ad, "en").text,
        format!("{INTRO}\n\n{quote}\n\n{END}")
    );
    let slot = ad.replace("class='ad'", "class='ad' data-ad-slot='quote'");
    assert_eq!(parse(&slot, "en").text, format!("{INTRO}\n\n{END}"));
}

#[test]
fn nested_editorial_quote() {
    let q =
        "It’s an overlapping stable of advocacy vehicles spanning the capital and the countryside.";
    let page=format!("<article><div class='entry-content single-content'><p>{INTRO}</p><p>{END}</p><blockquote><div class='free-body'><div data-testid='body-paragraph'><p><em>{q}</em></p></div></div></blockquote><p>{END}</p><p>{INTRO}</p></div></article>");
    assert_eq!(parse(&page, "en").text.matches(q).count(), 1);
    assert!(
        !parse(&page.replace("<blockquote>", "<blockquote hidden>"), "en")
            .text
            .contains(q)
    );
}
#[test]
fn quoted_source_heading_is_context() {
    let headline = "Residents want the next government to take on grocery giants";
    let page=format!("<div class='entry'><p>{INTRO}</p><p>{END}</p><blockquote><p><a href='/source'><em>{headline}</em></a></p><p><em>The survey reveals a country concerned about rising prices in the supermarket.</em></p></blockquote><p>{END}</p><p>{INTRO}</p></div>");
    let text = parse(&page, "en").text;
    assert!(text.contains(headline), "{text}");

    assert!(!parse(&page.replace("blockquote", "div"), "en")
        .text
        .contains(headline));
}
#[test]
fn roster() {
    let page=format!("<div class='entry'><p>{INTRO}</p><p>{END}</p><p><strong>District 6: </strong><strong><a href='/people/name'>Ryan Ripp</a></strong>, Lodi<br>Sauk and Dane counties</p><p>{END}</p><p>{INTRO}</p></div>");
    let text = parse(&page, "en").text;
    assert!(text.contains("Ryan Ripp"), "{text}");
}
