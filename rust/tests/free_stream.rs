use emalpha_newspaper::parse;

#[test]
fn free_stream_requires_consistent_article_flags_and_a_completed_boundary() {
    let story="The library on the north side of the city has reopened after a year of work on the original building.";
    let page = r#"<body><!--$?--><template id="B:0"></template>
        <div hidden id="S:0"><article><h1>Opening day</h1><div>STORY</div></article></div>
        <script>$RC("B:0","S:0")</script>
        <script>self.__next_f.push([1,"{\"content_has_paywall\":false,\"hasPaywall\":false,\"children\":[]}"])</script>
        <script>self.__next_f.push([1,"{\"paywall\":[[\"$\",\"$L\"]]}"])</script>"#.replace("STORY", story);
    assert_eq!(parse(&page, "en").text, story);
    for blocked in [
        page.replace("hasPaywall", "other"),
        page.replace("content_has_paywall", "other"),
        page.replace(r#"hasPaywall\":false"#, r#"hasPaywall\":true"#),
        page.replace("false", "true"),
        page.replace(
            r#"content_has_paywall\":false"#,
            r#"content_has_paywall\":falsehood"#,
        ),
        page.replace(r#"\"paywall\":"#, r#"\"component\":"#),
        page.replace("self.__next_f.push", "other"),
        page.replace("<article>", "<article class='locked_xyz'>"),
        page.replace("<article>", "<article class='paywall'>"),
        page.replace("<article>", "<article class='premium'>"),
        page.replace("<article>", "<article hidden>"),
        page.replace("$RC(", "// $RC("),
        format!("{page}<script>{{\"isAccessibleForFree\":false}}</script>"),
        format!("{page}<script>{{\"hasPaywall\":true}}</script>"),
    ] {
        assert_eq!(parse(&blocked, "en").text, "");
    }
}
#[test]
fn free_content_may_ship_translations_for_paid_content() {
    let page = r#"<body><!--$?--><template id="B:0"></template><div hidden id="S:0"><p>The local library will open next week following a lengthy refurbishment.</p></div>
    <script>$RC("B:0","S:0")</script>
    <script>self.__next_f.push([1,"{\"paywall\":{\"eyebrow\":{\"offers\":\"Subscribe\"}},\"accessLevel\":\"free\"}"])</script>"#;
    assert!(parse(page, "en").text.starts_with("The local library"));
    for bad in [
        page.replace("free", "paid"),
        page.replace("eyebrow", "body"),
        format!("{page}<div class='paywall'></div>"),
        page.replace("accessLevel", "unknown"),
    ] {
        assert_eq!(parse(&bad, "en").text, "");
    }
}
