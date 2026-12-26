use emalpha_newspaper::parse;

#[test]
fn complete_stream_restores_words_without_inserting_caption_or_changing_facts() {
    let lines = (0..12).map(|i| format!("The central bank issued report number {i} in the market with a forecast for the next year.")).collect::<Vec<_>>();
    let raw = lines.concat().replace(' ', "");
    let story = lines.join("</p><p>");
    let html = format!(
        r#"<title>Market report</title><script type="application/ld+json">{{"@type":"NewsArticle","headline":"Market report","articleBody":"{raw}"}}</script><body><!--$?--><template id="B:0"></template><!--/$--><div hidden id="S:0"><article><p>{story}</p></article></div><script>$RC("B:0","S:0")</script>"#
    );
    let expected = lines.join("\n\n");
    assert_eq!(parse(&html, "en").text, expected);
    let captioned = html.replacen(
        "</p>",
        "</p><p>Photograph of the central bank on Tuesday by our financial correspondent.</p>",
        1,
    );
    assert_eq!(parse(&captioned, "en").text, expected);
    for other in [
        html.replace("number 10 ", "number 99 "),
        html.replace("$RC", "$XX"),
    ] {
        assert_eq!(parse(&other, "en").text, raw);
    }
}
