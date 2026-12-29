use emalpha_newspaper::parse;

#[test]
fn a_component_default_slot_can_hold_the_one_declared_story() {
    const LINK: &str = "https://paper.example/news/growth";
    let page = format!(
        r#"<meta property="og:type" content="article"><meta property="og:url" content="{LINK}">
        <meta property="og:title" content="Central bank revises forecast… again (City Post)">
        <meta property="og:description" content="{A}">
        <article-layout><template v-slot:default="scope"><div role="main">
        <section><h2>Central bank revises forecast... again</h2><div>
        <p>{A}</p><div><p>Subscribe for updates</p></div>
        <h3>Spending outlook</h3><p>{B}</p>
        <p hidden>Unused text</p><p data-ad-slot="2">Purchase a subscription</p>
        </div></section></div></template></article-layout>"#
    );
    let extract = |s: &str| emalpha_newspaper::parse_with_url(s, LINK, "en").text;
    assert_eq!(extract(&page), format!("{A}\n\nSpending outlook\n\n{B}"));
    let linked = page.replace(
        "<p>The central bank",
        "<p>The <a href='/topics/bank'>central bank</a>",
    );
    assert_eq!(extract(&linked), extract(&page));
    for changed in [
        linked.replace("<a href", "<a rel='sponsored' href"),
        linked.replace("<a href", "<a v-if='subscribed' href"),
        linked.replace("<a href", "<a hidden href"),
        page.replace(
            &format!("<p>{A}</p>"),
            &format!("<p><a href='/other'>{A}</a></p>"),
        ),
        page.replace("<section>", "<section><template>")
            .replace("</section>", "</template></section>"),
        page.replace(
            "<meta property=\"og:type\"",
            "<meta property=\"og:title\" content=\"Conflict\"><meta property=\"og:type\"",
        ),
        page.replace("v-slot:default", "v-slot:sidebar"),
        page.replace("<template ", "<template v-if='loggedIn' "),
        page.replace("<article-layout>", "<article-layout hidden>"),
        page.replace("<section>", "<section data-private='true'>"),
        page.replace("<section>", "<aside>")
            .replace("</section>", "</aside>"),
        page.replace("<div role", "<div role='main'></div><div role"),
        page.replace(LINK, "https://paper.example/news/different"),
        page.replace("<h2>Central", "<h2>Other"),
        page.replace("og:description", "unknown"),
        page.replace("og:type", "unknown"),
        page.replace("<div>", "<div class='related'>"),
        page.replace("<div>", "<div class='paywall'>"),
        page.replace(&format!("<p>{A}</p>"), "<p>Different report</p>"),
        page.replace(
            "<section>",
            "<section><article><p>One</p><p>Two</p></article>",
        ),
    ] {
        assert_eq!(extract(&changed), "", "{changed}");
    }
}
const A:&str="The central bank expects the economy to grow at a much faster pace than the government originally announced.";
const B:&str="The central bank has suggested that government spending would need to be revised to reflect recent events.";
#[test]
fn split_editorial_columns() {
    let column = |s| {
        format!("<div><div class='article-column'><div><div class=article-column__content><p>{s}</p><p>{s}</p></div></div></div></div>")
    };
    let html=format!("<article><div class=article__main>{}<aside>Another report</aside>{}</div><div class=article-column__content><p>More stories</p></div></article>",column(A),column(B));
    let v = parse(&html, "en").text;
    assert!(
        v.contains(A) && v.contains(B) && !v.contains("More stories"),
        "{v}"
    );
}
#[test]
fn sections_in_scrolling_story() {
    let part = |s| {
        format!("<section class='content-slice scroll-section'><div><div><p>{s}</p><p>{s}</p><p>{s}</p></div></div></section>")
    };
    let html = format!(
        "<main><div class=slice-wrapper>{}</div><div hidden>{}</div><div class=slice-wrapper>{}</div></main>",
        part(A),
        part("Hidden statement"),
        part(B)
    );
    let v = parse(&html, "en").text;
    assert!(
        v.contains(A) && v.contains(B) && !v.contains("Hidden"),
        "{v}"
    );
}
#[test]
fn executive_summary_preceding_analysis() {
    let html=format!("<article><div><div><h2>Executive summary</h2><div><p>{A}</p><p>{A}</p><p>{A}</p></div></div><div class=prose-analysis>{}</div></div></article>",format!("<p>{B}</p>").repeat(8));
    let v = parse(&html, "en").text;
    assert!(v.contains(A) && v.contains(B), "{v}");
}
#[test]
fn article_preview_slot_only() {
    let html=format!("<meta property='og:title' content='The new plan for the city'><article-view title='The new plan for the city' :is-teaser-reading='true'><template v-slot:article-text='slotProps'><p>{A}</p><p>{B}</p><end-preview-card>Register now</end-preview-card></template><template v-slot:credits><p>Credits</p></template></article-view>");
    let v = parse(&html, "en").text;
    assert_eq!(v, format!("{A}\n\n{B}"));
    assert!(parse(&html.replace("title='The", "title='Other"), "en")
        .text
        .is_empty());
}
