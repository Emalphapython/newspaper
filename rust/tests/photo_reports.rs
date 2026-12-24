use emalpha_newspaper::parse;
const FIRST: &str =
    "The city council approved the construction of two new hospitals in the northern district.";
const LAST: &str =
    "Funding for both hospitals will come from the provincial government's infrastructure program.";
#[test]
fn gallery_is_the_story() {
    let slide = |text| {
        format!("<div class='gallery-item'><img><div class='gallery-item__text'><div class='gallery-item__content'>{text}</div></div></div>")
    };
    let page=format!("<title>New regional hospitals approved</title><body class='article-gallery'><div class='gallery'><header><h1>New regional hospitals approved</h1></header><main>{}{}{}<aside>{}</aside><div hidden>{}</div></main></div>",slide(FIRST),slide(FIRST),slide(LAST),slide("An unrelated story on city development should not appear here in this financial article."),slide("This news is restricted and must not be copied to the body of the city development story."));
    assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
    assert!(!parse(&page.replace("article-gallery", "other"), "en")
        .text
        .contains(LAST));
}
#[test]
fn numbered_photo_report() {
    let page=format!("<title>New regional hospitals approved</title><section><h1>New regional hospitals approved</h1><div class='slide' data-index='1'><img><p class='caption-img-detail'>{FIRST}</p></div><div class='slide' data-index='2'><img><p class='caption-img-detail'>{LAST}</p></div></section>");
    assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
}

#[test]
fn photo_caption_preserves_paragraphs_and_direct_text() {
    let caption = |inner: &str| {
        let page = format!("<title>City council approves construction</title><section><h1>City council approves construction</h1><img><div class='news-detail-caption'>{inner}</div></section>");
        parse(&page, "en").text
    };
    assert_eq!(
        caption(&format!("<p>{FIRST}</p><p>{LAST}</p>")),
        format!("{FIRST}\n\n{LAST}")
    );
    assert_eq!(
        caption(&format!(
            "Intro.<p>{FIRST}</p>Mid<!-- note -->dle.<p>  </p><p>{LAST}</p>End."
        )),
        format!("Intro.\n\n{FIRST}\n\nMiddle.\n\n{LAST}\n\nEnd.")
    );
}
