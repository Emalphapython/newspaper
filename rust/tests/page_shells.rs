use emalpha_newspaper::parse;
const A:&str="The town will open the new railway station in the centre of the city in time for the summer holidays.";
const B: &str =
    "The first train will leave from the eastern platform on the morning of the opening ceremony.";
fn check(page: &str, blocked: &str) {
    assert_eq!(parse(page, "en").text, format!("{A}\n\n{B}"));
    assert!(parse(blocked, "en").text.is_empty());
}
#[test]
fn theme_page_shell() {
    let page = format!(
        r#"<div class="outer-ad"><div id="td-outer-wrap"><div class="td-transition-content-and-menu td-content-wrap"><article><h1>Opening day</h1><div class="td-post-content"><p>{A}</p><div class=ad><p>{B}</p></div><p>{B}</p></div></article></div></div></div>"#
    );
    check(&page, &page.replace("td-outer-wrap", "ad-slot"));
}
#[test]
fn menu_index_on_page_layout() {
    let page = format!(
        r#"<div id="layout" class="normal menu-item-13"><div class="article article-detail"><h1>Opening day</h1><p>{A}</p><p>{B}</p></div></div>"#
    );
    check(&page, &page.replace("layout", "menu"));
}
#[test]
fn branded_skin_modifier() {
    let page = format!(
        r#"<div class="e-ads-branding e-ads-branding--be-native"><h1>Opening day</h1><main><p>{A}</p><p>{B}</p></main></div>"#
    );
    check(&page, &page.replace("be-native", "promo"));
}
#[test]
fn registration_for_another_story() {
    let page = format!(
        r#"<div class="e-ads-branding"><h1>Opening day</h1><main><p>{A}</p><p>{B}</p></main><article class="e-web-aktualne-articles-card-horizontal"><a href="/other"><span data-e-data-layer-trigger-payload-value="{{&quot;event&quot;:&quot;article_click&quot;,&quot;item&quot;:{{&quot;premium&quot;:&quot;registration&quot;}}}}"></span></a></article></div>"#
    );
    check(
        &page,
        &page.replace("articles-card-horizontal", "current-article"),
    );
    assert!(parse(&page.replace("<main>", "<main class=paywall>"), "en")
        .text
        .is_empty());
}
