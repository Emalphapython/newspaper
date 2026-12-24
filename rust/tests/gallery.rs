use emalpha_newspaper::parse;
#[test]
fn numbered_gallery_prose() {
    let a = "The committee met to discuss the report on the flooding in town.";
    let b = "The river reached its highest level in 20 years on Monday.";
    let c = "The board plans to release the full report on Tuesday.";
    for (tag, class, open, close) in [
        (
            "article",
            "gallery-item",
            "<figure><img></figure><figcaption class='gallery-caption'>",
            "</figcaption>",
        ),
        (
            "div",
            "galleryItem",
            "<figure><img><figcaption>",
            "</figcaption></figure>",
        ),
    ] {
        let mut html = String::from("<section>");
        for (i, s) in [a, b, c].iter().enumerate() {
            html.push_str(&format!(
                "<{tag} class='{class}' data-index='{i}'>{open}<p>{s}</p>{close}</{tag}>"
            ));
        }
        html.push_str("<article hidden class='gallery-item' data-index='4'><figcaption><p>The board has hidden these early findings from the committee.</p></figcaption></article></section>");
        assert_eq!(parse(&html, "en").text, format!("{a}\n\n{b}\n\n{c}"));
    }
}
#[test]
fn numbered_gallery_follows_same_page_across_containers() {
    let a = "The island is home to many of the region's rarest species of wildlife.";
    let b = "The local council has agreed to preserve the wetlands for future generations.";
    let slide = |i, page, text| {
        format!("<div class='galleryItem' data-index='{i}' data-page-url='{page}'><figure><img><figcaption><p>{text}</p></figcaption></figure></div>")
    };
    let html = format!(
        "<section>{}{}</section><aside>Advertisement</aside><section>{}</section>",
        slide(1, "/birds", a),
        slide(
            1,
            "/sports",
            "The local team lost in the first round of the finals."
        ),
        slide(2, "/birds", b)
    );
    assert_eq!(parse(&html, "en").text, format!("{a}\n\n{b}"));
}
