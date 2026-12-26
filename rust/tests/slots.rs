use emalpha_newspaper::parse;

#[test]
fn nested_stream_slot_requires_a_completed_parent() {
    let story = "The station will reopen in May after crews finish replacing the roof.";
    let html = format!(
        r#"<body><!--$?--><template id="B:0"></template>
        <div hidden id="S:0"><template id="P:1"></template></div>
        <div hidden id="S:1"><!--$?--><template id="B:2"></template></div>
        <script>$RS("S:1","P:1")</script>
        <script>$RC("B:0","S:0")</script>
        <div hidden id="S:2"><!--$?--><template id="B:3"></template></div>
        <script>$RC("B:2","S:2")</script>
        <div hidden id="S:3"><article><p>{story}</p></article></div>
        <script>$RC("B:3","S:3")</script>"#
    );
    assert_eq!(parse(&html, "en").text, story);
    for variant in [
        html.replace(r#"$RC("B:0","S:0")"#, ""),
        html.replace(r#"$RS("S:1","P:1")"#, ""),
        html.replace(r#"id="P:1""#, "id='P:2'"),
        html.replace("hidden id=", "aria-hidden=true hidden id="),
        html.replace("<script>$RS", "<script>// $RS"),
        html.replace("<body>", "<body class='paywall'>"),
    ] {
        assert_eq!(parse(&variant, "en").text, "");
    }
}
