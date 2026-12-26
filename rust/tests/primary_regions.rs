use emalpha_newspaper::parse;
const A:&str="The council plans to rebuild several homes that were badly damaged during the recent storms in the city.";
const B:&str="The project has been approved by the local board and will cost over a million dollars for each of the new houses.";
#[test]
fn linked_video_carousel_inside_report() {
    let lead="Une sanction XXL. La Commission a pris la décision de sanctionner les entreprises du secteur.";
    let media="<li class='carousel__item'><a href='/video' role='button' aria-haspopup='dialog' class='card-shuffle'><p class='card-shuffle__title'><span class='card-shuffle__title-text'>What is the future of investment in the stock market?</span></p><span class='sr-only'>vidéo 1 minute 30</span></a></li>".repeat(40);
    let page=format!("<html lang='fr'><meta property='og:description' content='{A}'><main><article><section><div><p class='c-chapo'>{A}</p></div></section><section><div class='c-body'><p>{lead}</p></div></section><section><div><section class='carousel shuffle-videos'><ul class='carousel__list'>{media}</ul></section></div></section></article></main>");
    assert_eq!(parse(&page, "fr").text, format!("{A}\n\n{lead}"));
}
#[test]
fn ad_column_around_article() {
    let page=format!("<p>By the local press office and the city news team today.</p><div id='layout-ads-container'><div id='contentarticle'><p>{A}</p><p>{B}</p></div></div>");
    let text = parse(&page, "en").text;
    assert!(text.contains(A) && text.contains(B), "{text}");
    assert!(!parse(
        &page.replace("id='contentarticle'", "hidden id='contentarticle'"),
        "en"
    )
    .text
    .contains(A));
}
#[test]
fn read_more_panels() {
    let page=format!("<div id='readmore-root'><div id='story-content'><div class='field--name-body'><p>{A}</p></div></div><div id='readmore-box'>Read More</div><div id='story-hidden'><div class='field--name-body'><p>{B}</p><p>{B}</p></div></div></div>");
    assert!(parse(&page, "en").text.starts_with(A));
    assert!(!parse(
        &page.replace("id='story-hidden'", "hidden id='story-hidden'"),
        "en"
    )
    .text
    .contains(B));
}
#[test]
fn related_story_rows() {
    let row=format!("<div class='views-row'><div class='similar-topic detail-new'><div class='article-container'><p>{B}</p><p>{B}</p></div></div></div>");
    let page=format!("<section><div class='article-container'><p>{A}</p></div></section><div class='view-content'>{row}{row}</div>");
    assert_eq!(parse(&page, "en").text, A);
}
