use emalpha_newspaper::parse;

#[test]
fn free_stream_requires_unlocked_article_and_free_body() {
    let page = r#"<body><!--$?--><template id="B:0"></template>
    <div hidden id="S:0"><div class="paywall"><p>The old library will reopen next week after a year of repairs to the original reading room.</p></div></div>
    <script>$RC("B:0","S:0")</script>
    <script>self.__next_f.push([1,"{\"isLocked\":false,\"disable-paywall\":false,\"is-trial-focus-paywall-enabled\":false,\"className\":\"paywall\",\"cssSelector\":\".paywall\",\"isAccessibleForFree\":true},\"isAccessibleForFree\":true,\"mainEntityOfPage\":{}"])</script>"#;
    assert!(parse(page, "en").text.starts_with("The old library"));
    let feed = r#"<script>self.__next_f.push([1,"a9:[\"$\",\"$L4\",null,{\"boundaryType\":\"news-list\",\"children\":[\"$\",\"$L7\",null,{\"items\":[{\"headline\":\"Other news\",\"targetUrl\":\"/other\",\"locked\":true}]}]}]"])</script>"#;
    let with_feed = format!("{page}{feed}");
    assert_eq!(parse(&with_feed, "en").text, parse(page, "en").text);
    for bad in [
        with_feed.replace("news-list", "article"),
        format!("{with_feed}<script>{{\"locked\":true}}</script>"),
        with_feed.replace("isLocked", "unrelated"),
        page.replace("isLocked", "unrelated"),
        page.replace("false", "true"),
        page.replace("true", "false"),
        page.replace("true}", "trueish}"),
        page.replace(".paywall", ".other"),
        page.replace("self.__next_f.push", "other"),
        page.replace("$RC(", "// $RC("),
        format!("{page}<div class='paywall'></div>"),
        format!("{page}<script>{{\"isLocked\":true}}</script>"),
        format!("{page}<script>{{\"isAccessibleForFree\":false}}</script>"),
    ] {
        assert_eq!(parse(&bad, "en").text, "");
    }
}
