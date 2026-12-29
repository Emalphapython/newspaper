use emalpha_newspaper::parse;
const A:&str="The central bank has decided to keep interest rates at their current level because inflation has yet to return to target.";
const B:&str="The board will review its decision at the next meeting when new data on prices and employment will be available.";
#[test]
fn repeated_media_wrappers_in_one_story() {
    let row = |s| {
        format!(
            "<div><div><div><div class=lite-youtube-disabled><p>{s}</p></div></div></div></div>"
        )
    };
    let html = format!(
        "<article>{}{}<aside>{}</aside></article><article>{}</article>",
        row(A),
        row(B),
        row("A recent survey of the region shows there are more houses."),
        row(B)
    );
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}
#[test]
fn ad_setting_on_visible_prose() {
    let html=format!("<div class=nd-detail><div class='edittor-content ads-block-content'><p>{A}</p><p>{B}</p></div></div>");
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
    let other = html.replace("nd-detail", "other");
    assert_eq!(parse(&other, "en").text, format!("{A}\n\n{B}"));
    assert!(parse(
        &other.replace(
            "class='edittor-content",
            "data-ad-slot='top' class='edittor-content"
        ),
        "en"
    )
    .text
    .is_empty());
}
#[test]
fn long_line_break_body_outscores_short_headlines() {
    let story="한국은행은 반도체 수출 호조를 바탕으로 올해 경제성장률 전망치를 올렸다. 하반기에는 경기가 회복될 전망이다.".repeat(4);
    let cards = "<p>시한 지났는데 전공의 복귀 미미한 상황이다.</p>".repeat(7);
    let page=format!("<article><div class=article_con itemprop=articleBody>{story}<br><br>{story}<br><br>{story}</div></article><div>{cards}</div>");
    let body = parse(&page, "ko").text;
    assert_eq!(body.matches(&story).count(), 3);
    assert!(!body.contains("전공의"));
}
#[test]
fn metadata_preview_cannot_hide_completed_prose() {
    let html = format!(
        r#"<title>City report</title><meta property="og:type" content="article"><script type="application/ld+json">{{"@type":"NewsArticle","headline":"City report","articleBody":"The board met on Monday to discuss the latest figures for the city."}}</script><body><!--$?--><template id="B:1"></template><!--/$--><div hidden id="S:2"><div class="prose"><p>{A}</p><p>{B}</p></div></div><script>$RC("B:1","S:2")</script>"#
    );
    assert!(parse(&html, "en").text.contains(B));
}
