use emalpha_newspaper::parse;

const FACT: &str = "The factory will deliver 750 new batteries to the station this year.";
const FIRST: &str =
    "The regional government is planning to make a new investment in its energy network.";
const SECOND: &str =
    "The local authorities will vote on the plans for the new solar power station on Friday.";

#[test]
fn featured_photo_matches_selected_excerpt() {
    let image = format!("<div class='article-image article-featured-image'><img src='a.jpg'><div class='article-image-caption'>{FACT}</div></div>");
    for (media, expected) in [
        (image.clone(), 1),
        (format!("<div hidden>{image}</div>"), 0),
    ] {
        let html = format!("<div class='article-wrapper'><div class='article-header'><div class='article-excerpt'>{FIRST}</div></div>{media}<div class='article-body' hidden><p>{SECOND}</p></div></div>");
        let t = parse(&html, "en").text;
        assert!(t.contains(FIRST) && !t.contains(SECOND), "{t}");
        assert_eq!(t.matches(FACT).count(), expected, "{t}");
    }
}

#[test]
fn headline_image_matches_selected_prose() {
    let html=format!("<article><div><img class='wp-post-image' alt='Local energy bill'></div><p class='in-figura__legenda'>{FACT}<span>Credit</span></p><h1>Local energy bill</h1><div><p>{FIRST}</p><p>{SECOND}</p></div></article>");
    let t = parse(&html, "en").text;
    assert_eq!(t.matches(FACT).count(), 1, "{t}");
}

#[test]
fn article_carousel_surrounded_by_prose() {
    let image=format!("<div class='f-carousel__slide'><picture><img src='b.jpg'></picture><figcaption>{FACT}</figcaption></div>");
    let html=format!("<article><p>{FIRST}</p><div><div><div class='f-carousel'>{image}{image}<div class='f-carousel__slide' hidden><img><figcaption>Unreleased production forecast for the first month.</figcaption></div></div></div></div><p>{SECOND}</p></article>");
    let t = parse(&html, "en").text;
    assert_eq!(t.matches(FACT).count(), 1, "{t}");
    assert!(!t.contains("Unreleased"));
}
#[test]
fn lead_photo_caption_needs_image_and_selected_body() {
    let page=format!("<div class='x_postContent'><div class='x_postMainImageInfo'><div><picture><img src='a.jpg'></picture></div><span class='x_postMainImageCaption'>{FACT}</span></div><div class='y_postBodyContainer'><p>{FIRST}</p><p>{SECOND}</p></div></div>");
    assert!(parse(&page, "pt").text.starts_with(FACT));
    for bad in [
        page.replace("<span", "<span hidden"),
        page.replace("<img src='a.jpg'>", ""),
        page.replace("y_postBodyContainer", "other"),
    ] {
        assert!(!parse(&bad, "pt").text.contains(FACT));
    }
}
