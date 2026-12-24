use emalpha_newspaper::parse;

const STORY: &str = "The coastal towns will see strong winds and heavy rain through the night.";

#[test]
fn numeric_social_taxonomy_on_a_published_post() {
    let page = format!("<div class='type-post status-publish category-social-networks social-net-123'><article><div class='elementor-widget elementor-widget-theme-post-content'><p>{STORY}</p></div><div class='social-net-123'><p>{STORY}</p></div></article></div>");
    assert_eq!(parse(&page, "en").text, STORY);
    for widget in ["social-net-", "social-net-links", "social-net-123 promo"] {
        assert!(parse(&page.replace("social-net-123", widget), "en")
            .text
            .is_empty());
    }
}

#[test]
fn wallpaper_surrounds_the_main_article() {
    let page = format!("<main><div class='ad-wallpaper-surface'><section><article><p>{STORY}</p><div class='ad'><p>{STORY}</p></div></article></section></div></main>");
    assert_eq!(parse(&page, "en").text, STORY);
    for slot in ["ad-wallpaper", "ad-wallpaper-surface promo"] {
        assert!(parse(&page.replace("ad-wallpaper-surface", slot), "en")
            .text
            .is_empty());
    }
    assert!(parse(&page.replace("main", "div"), "en").text.is_empty());
}
