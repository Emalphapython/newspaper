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
    let label = page.replace("td-outer-wrap", "ad-slot");
    assert_eq!(parse(&label, "en").text, parse(&page, "en").text);
    let slot = page.replace("class=ad>", "class=ad data-ad-slot='inline'>");
    check(
        &slot,
        &slot.replace(
            "id=\"td-outer-wrap\"",
            "id=\"ad-slot\" data-ad-slot='outer'",
        ),
    );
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

#[test]
fn branded_layout_keeps_only_visible_paragraphs_before_a_wall() {
    let page = format!(
        r#"<meta property="og:type" content="article"><meta property="og:title" content="Opening day">
        <div class="news-ads-branding"><h1>Opening day</h1><main>
        <div class="story-body--access-wall"><div class="prose">
        <p>{A}</p><article class="related"><p>Another story</p></article><p>{B}</p>
        </div><div><div class="offer--paywall"><p>Members only paragraph.</p></div></div></div>
        <p>Other card</p></main></div>"#
    );
    assert_eq!(parse(&page, "en").text, format!("{A}\n\n{B}"));
    for blocked in [
        page.replace("<main>", "<main class='paywall'>"),
        page.replace("<main>", "<main data-access='private'>"),
        page.replace("<main>", "<main hidden>"),
        page.replace("<p>", "<p hidden>"),
        page.replace("<p>", "<p data-status='draft'>"),
        page.replace("<h1>", "<h1 hidden>"),
        format!(
            r#"{page}<script type="application/ld+json">{{"@type":"NewsArticle","isPublished":false}}</script>"#
        ),
        page.replace("<h1>Opening day", "<h1>Other headline"),
        page.replace("class=\"prose\"", "hidden"),
        page.replace("class=\"prose\"", "data-status='draft'"),
        page.replace("class=\"prose\"", "data-premium='true'"),
        page.replace("class=\"prose\"", "class='subscriber-only'"),
        page.replace("class=\"prose\"", "class='related'"),
        page.replace("class=\"prose\"", "class='paywall'"),
        page.replace("offer--paywall", "offer--newsletter") + "<aside class=paywall></aside>",
    ] {
        assert!(parse(&blocked, "en").text.is_empty(), "{blocked}");
    }
}
