use emalpha_newspaper::parse;
#[test]
fn a_caption_next_to_the_headline_photo_belongs_to_the_selected_story() {
    let caption = "GDP rose 5.29% through the second quarter of this year. (Photo by Lee)";
    let page=format!("<h1>Growth outlook for the coming year</h1><div><div class='img-detail-desk'><img alt='Growth outlook for the coming year'></div><div>{caption}</div><div itemprop='articleBody'><p>The central bank published its updated economic forecasts on Monday.</p><p>The government plans to boost investment in infrastructure across the country.</p></div></div>");
    let t = parse(&page, "en").text;
    assert!(
        t.starts_with(caption) && t.contains("boost investment"),
        "{t}"
    );
    for invalid in [
        page.replace("<img alt='Growth", "<img alt='Other"),
        page.replace("<div>GDP", "<div hidden>GDP"),
        page.replace("itemprop", "other"),
    ] {
        assert!(!parse(&invalid, "en").text.contains(caption));
    }
}
