use emalpha_newspaper::parse;

const FIRST: &str = "The board voted to approve the plans for the new library on Monday.";
const LAST: &str = "The library will offer classes to help adults improve their computer skills.";

#[test]
fn marked_summary_can_precede_an_explicit_body() {
    let html = format!(
        "<main><article><div class='dek'>A new beginning for the city</div>\
        <div itemprop='articleBody'><p>{FIRST}</p><p>{LAST}</p></div></article>\
        <article><div class='dek'>A neighboring story about the news of the day.</div>\
        <p>The editors are putting the story on the front page in the morning.</p></article></main>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("A new beginning for the city\n\n{FIRST}\n\n{LAST}")
    );
}

#[test]
fn written_caption_and_photo_credit_can_surround_body_prose() {
    let html = format!(
        "<article><div itemprop='articleBody'>\
        <div class='photo'><img src='front.jpg'><div class='credit'>AP</div></div>\
        <p>{FIRST}</p><p>{LAST}</p>\
        <div><img src='side.jpg'><div><div class='captionText'>\
        <p>A view of the library from the east.</p><p class='credit'>Credit: AP</p></div></div></div>\
        </div></article>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("AP\n\n{FIRST}\n\n{LAST}\n\nA view of the library from the east.")
    );
}

#[test]
fn keep_a_nested_media_summary_with_its_story() {
    let html = format!(
        "<main><article><div><div itemprop='associatedMedia'><ul><li><div class='summary'>\
        <p>This is the new library during the first week of construction.</p></div></li></ul></div></div>\
        <div itemprop='articleBody'><p>{FIRST}</p><p>{LAST}</p></div></article>\
        <article><div class='captionText'><p>A photo from another report.</p></div></article></main>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!(
            "This is the new library during the first week of construction.\n\n{FIRST}\n\n{LAST}"
        )
    );
}

#[test]
fn keep_a_marked_intro_before_the_body() {
    let html = format!(
        "<div><h1>New library</h1><p class='news-intro'>City plans new library</p><div class='article-text'><p>{FIRST}</p><p>{LAST}</p></div></div>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("City plans new library\n\n{FIRST}\n\n{LAST}")
    );
}

#[test]
fn linked_opening_needs_an_independent_sentence() {
    let link = "<a href='/story'>You truly are an icon</a>.";
    let intro = format!("<p>Oh, RiRi. {link}</p>");
    let html = format!("<div class='article-text'>{intro}<p>{FIRST}</p></div>");
    assert_eq!(
        parse(&html, "en").text,
        format!("Oh, RiRi. You truly are an icon.\n\n{FIRST}")
    );
    assert_eq!(parse(&intro, "en").text, "");
    let promo = format!("<div class='article-text'><p>See also {link}</p><p>{FIRST}</p></div>");
    assert_eq!(parse(&promo, "en").text, FIRST);
}
