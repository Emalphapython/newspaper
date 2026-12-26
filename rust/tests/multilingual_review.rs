use emalpha_newspaper::parse;

const LEAD: &str = "The board voted on Monday to build a branch of the public library.";
const QUOTE: &str = "The mayor said it would be a place where children could learn and read.";
const OTHER: &str = "More reports from the local elections can be found on the website.";

#[test]
fn keeps_marked_paragraphs_from_the_same_article_together() {
    let html = format!(
        "<article><div><p itemprop='articleBody'>{LEAD}</p>\
         <p itemprop='articleBody'>{QUOTE}</p></div></article>\
         <article><p itemprop='articleBody'>{OTHER}</p></article>"
    );
    assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{QUOTE}"));
}

#[test]
fn keeps_the_body_but_excludes_related_stories_in_a_shared_layout() {
    let html = format!(
        "<div class='trt-article-body-wrapper-with-related'>\
         <div id='TRT-ARTICLE-BODY-ID'><div><p>{LEAD}</p><p>{QUOTE}</p></div></div>\
         <div class='related'><p>{OTHER}</p></div></div>"
    );
    assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{QUOTE}"));
    let unrelated = html.replace("TRT-ARTICLE-BODY-ID", "other-stories");
    assert!(parse(&unrelated, "en").text.is_empty());
}

#[test]
fn membership_benefits_do_not_outscore_the_visible_preview() {
    let html = format!(
        "<article><div class='article-body'><div><p>{LEAD}</p></div></div>\
         <div class='m-login js-standby'><div class='m-login__merit-wrap'>\
         <p>Read as many of the stories as you want with a weekly pass.</p>\
         <p>The most important articles will be delivered to your inbox every day.</p>\
         <p>Take a look at the newest offers for members of the club.</p>\
         </div></div></article>"
    );
    assert_eq!(parse(&html, "en").text, LEAD);
    assert!(parse(&html.replace(LEAD, ""), "en").text.is_empty());
}
