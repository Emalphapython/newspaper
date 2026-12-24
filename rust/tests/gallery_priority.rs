use emalpha_newspaper::parse;

#[test]
fn sibling_gallery_cannot_outweigh_an_explicit_story() {
    let story = [
        "The committee met to discuss the report on the flooding in town and agreed to publish its findings.",
        "The river reached its highest level in twenty years on Monday after two weeks of steady rain.",
        "The board plans to release the full report on Tuesday with recommendations for flood defences.",
    ];
    let mut html = format!("<main><article><h1>Flood report</h1><div class='article-body'><p>{}</p></div></article><section>",story.join("</p><p>"));
    for i in 0..4 {
        html.push_str(&format!("<div class='galleryItem' data-index='{i}'><figure><img><figcaption><p>The football team reached the final round of the tournament after winning game {i} in the last minute of play on Saturday.</p><p>The captain thanked the crowd for supporting the team throughout the long season and for travelling across the country for the game.</p></figcaption></figure></div>"));
    }
    html.push_str("</section></main>");
    assert_eq!(parse(&html, "en").text, story.join("\n\n"));
}
