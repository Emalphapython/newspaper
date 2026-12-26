use emalpha_newspaper::parse;

#[test]
fn only_completed_story_can_restore_the_confirmed_headline() {
    let title = "Currency report EUR/PLN moves lower this week";
    let html = format!(
        r#"<title>{title}</title><meta property="og:title" content="{title}"><body><!--$?--><template id="B:1"></template><div hidden id="S:2"><article><h1>{title}</h1><p>The central bank published the results of its review on Tuesday morning.</p></article></div><script>$RC("B:1","S:2")</script>"#
    );
    assert_eq!(parse(&html, "en").title, title);
    assert_ne!(
        parse(&html.replace("$RC", "unconfirmed"), "en").title,
        title
    );
}
