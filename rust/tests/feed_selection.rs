use emalpha_newspaper::parse;
const A: &str =
    "The official report said that imports rose by 18 percent in the first half of the year.";
const B: &str =
    "The government's office is working on a new solution to tackle the challenges in the market.";
const C: &str =
    "The national sports team came home with the championship trophy after winning the game.";
#[test]
fn detail_over_feed() {
    for (detail, feed) in [
        (
            "<div class='news-item-detail'><div class='news-item_text'>X</div></div>",
            "<div class='posts news-list'><div class='news-list_item article'>Y</div></div>",
        ),
        (
            "<article><div class='artikel__content'>X</div></article>",
            "<div class='section__list--col'><div class='card__item--horizon'>Y</div></div>",
        ),
    ] {
        let page = format!(
            "{}{}",
            detail.replace("X", &format!("<p>{A}</p><p>{B}</p>")),
            feed.replace("Y", &format!("<p>{C}</p>").repeat(24))
        );
        assert_eq!(parse(&page, "en").text, format!("{A}\n\n{B}"));
        let padded = page.replace("class='", "class='  ").replace("'>", "  '>");
        assert_eq!(parse(&padded, "en").text, format!("{A}\n\n{B}"));
    }
}
#[test]
fn split_prose() {
    for (container,block) in [
 ("<article><div class='article_body highLightSearchTarget'>X</div></article>","<div><p>Y</p></div>"),
 ("<article>X</article>","<div class='wrapper--detail'><div class='wrapper--detail__body'><p>Y</p></div></div>"),
 ("<article>X</article>","<div id='columns-wrapper-1'><div><div class='article__content'><p>Y</p></div></div></div>")]{
 let page=container.replace("X",&format!("{}{}",block.replace("Y",A),block.replace("Y",B).replace("-1","-2")));
 assert_eq!(parse(&page,"en").text,format!("{A}\n\n{B}"));
 }
}
#[test]
fn lead_in_card() {
    let page=format!("<div class='article-card'><p class='lead3'>{A}</p><article class='article-body'><p>{B}</p><p>{C}</p></article></div>");
    assert_eq!(parse(&page, "en").text, format!("{A}\n\n{B}\n\n{C}"));
}
