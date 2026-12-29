use emalpha_newspaper::parse;

#[test]
fn color_utilities_do_not_restrict_a_declared_free_stream() {
    let url = "https://news.example.org/council";
    let page = format!(
        r#"<script type="application/ld+json">{{"@graph":[{{"@type":"NewsArticle","isAccessibleForFree":true,"url":"{url}","headline":"Council votes on land sale"}}]}}</script>
        <body><span class="bg-premium-soft text-premium">Subscription offers</span>
        <p class="border-premium"><a href="/subscribe" class="text-premium">Join us</a></p>
        <!--$?--><template id="B:0"></template><!--/$-->
        <div hidden id="S:0"><article><h1>Council votes on land sale</h1><p>{STORY}</p></article></div>
        <script>$RC("B:0","S:0")</script>"#
    );
    let extract = |s: &str| emalpha_newspaper::parse_with_url(s, url, "en").text;
    assert_eq!(extract(&page.replace("premium", "accent")), STORY);
    assert_eq!(extract(&page), STORY);
    for changed in [
        page.replace(":true", ":false"),
        page.replace(":true", ":true,\"isPrivate\":true"),
        page.replace("isAccessibleForFree", "unknown"),
        page.replace(url, "https://news.example.org/other"),
        page.replace("<h1>Council", "<h1>Mayor"),
        page.replace("bg-premium-soft", "bg-premium-soft premium"),
        page.replace("<article>", "<article class='premium-story'>"),
        page.replace("<article>", "<article data-access='premium'>"),
        page.replace("<article>", "<article class='paywall'>"),
        page.replace("id=\"S:0\"", "id=\"S:9\""),
    ] {
        assert_eq!(extract(&changed), "", "{changed}");
    }
}
const STORY:&str="The council voted to sell the land for 1.5 million dollars after a lengthy meeting on Monday night. The proceeds will be used for much needed public housing.";

#[test]
fn an_ad_without_premium_inventory_is_not_a_story_access_flag() {
    let page = format!(
        r#"<body><div class="ad-container no-premium"><div>Advertisement</div></div>
        <!--$?--><template id="B:0"></template><!--/$-->
        <div hidden id="S:0"><article><p>{STORY}</p></article></div>
        <script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(parse(&page, "en").text, STORY);
    for bad in [
        page.replace("no-premium", "premium"),
        page.replace("no-premium", "no-premium premium-story"),
        page.replace("no-premium", "no-premium-access"),
        page.replace("ad-container", "story"),
        page.replace("<article>", "<article data-level='premium'>"),
        page.replace("<article>", "<article class='paywall'>"),
        page.replace("id=\"S:0\"", "id=\"S:8\""),
    ] {
        assert_eq!(parse(&bad, "en").text, "", "{bad}");
    }
}

#[test]
fn literal_stylesheet_can_be_hosted_on_a_cdn() {
    let page = format!(
        r#"<body><!--$?--><template id="B:0"></template><!--/$--><div hidden id="S:0"><article><template id="P:2"></template></article></div><div hidden id="S:2"><p>{STORY}</p></div><script>$RS("S:2","P:2")</script><script>$RR("B:0","S:0",[["https://static.example.org/build-v1.23/_next/static/chunks/story.css?dpl=abc123","next"]])</script>"#
    );
    assert_eq!(parse(&page, "en").text, STORY);
    for bad in [
        page.replace("story.css", "story.js"),
        page.replace("abc123", "abc()"),
        page.replace("id=\"B:0", "id=\"B:3"),
        page.replace("<article>", "<article class='paywall'>"),
    ] {
        assert_eq!(parse(&bad, "en").text, "");
    }
}
#[test]
fn deferred_script_requires_matching_loader() {
    let page = format!(
        r#"<body><!--$?--><template id="B:0"></template><!--/$--><div hidden id="S:0"><article><p>{STORY}</p></article></div><script type="abcdefabcdefabcdefabcdef-text/javascript">$RC("B:0","S:0")</script><script src="/cdn-cgi/scripts/7d0fa10a/cloudflare-static/rocket-loader.min.js" data-cf-settings="abcdefabcdefabcdefabcdef-|49" defer></script>"#
    );
    assert_eq!(parse(&page, "en").text, STORY);
    for bad in [
        page.replace("abcdef-|", "123456-|"),
        page.replace("rocket-loader", "other"),
        page.replace("<article>", "<article class='paywall'>"),
    ] {
        assert_eq!(parse(&bad, "en").text, "");
    }
}
#[test]
fn loading_status_is_not_an_existing_article() {
    let page = format!(
        r#"<meta property="og:type" content="article"><body><!--$?--><template id="B:0"></template><main aria-busy="true" aria-label="Checking for updates"><p role="status">Checking for updates</p></main><!--/$--><div hidden id="S:0"><article><p>{STORY}</p></article></div><script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(parse(&page, "en").text, STORY);
}

#[test]
fn streamed_article_keeps_opening_before_nested_prose() {
    let lines=[
"The local school board voted to rebuild the library after a long period of debate about the use of the property.",
"The project is now expected to take at least three years to complete, according to the official report.",
"Community leaders welcomed the decision and promised to help the school raise funds for new books and equipment.",
"The chief executive of the library trust has called the plans a major turning point for the region, with school visits to the new library likely to begin in the second half of the year. The company has also released plans for a number of smaller projects in nearby towns.",
"Another key issue is the cost of the development, which has grown as a result of the need for a different design that will allow the library to remain open to the public for part of the time. A number of leading local businesses have promised to help with the new costs.",
"The chair of the school board said that more details would be available at a meeting next month and members of the public would be able to ask questions about the new library and its opening hours. The local council will also publish an update on the plans for the library."
];
    let panel = |i: usize| {
        format!(
            "<div class='payload-richtext prose'><p>{}</p></div>",
            lines[i]
        )
    };
    let page = format!(
        r#"<body><!--$?--><template id="B:0"></template><!--/$--><div hidden id="S:0"><article>{}<div class="ad">Commercial offer for our readers</div>{}<div><div>{}<div style="display:grid;grid-template-rows:1fr"><div style="overflow:hidden">{}{}{}</div></div></div></div></article></div><script>$RC("B:0","S:0")</script>"#,
        panel(0),
        panel(1),
        panel(2),
        panel(3),
        panel(4),
        panel(5)
    );
    assert_eq!(parse(&page, "en").text, lines.join("\n\n"));
}

#[test]
fn dynamic_stylesheet_completes_nested_stream_only_with_proven_insertions() {
    let page = format!(
        r#"<meta property="og:type" content="article"><body>
<!--$?--><template id="B:1"></template><main aria-busy="true"></main><!--/$-->
<div hidden id="S:1"><template id="P:3"></template></div>
<div hidden id="S:3"><template id="P:6"></template></div>
<script>$RS("S:3","P:3")</script>
<div hidden id="S:6"><main><p>{STORY}</p></main></div>
<div hidden id="S:8"><p>This separate hidden block must never be included in the published story.</p></div>
<script>$RS("S:6","P:6")</script>
<script>$RR("B:1","S:1",[["/_next/static/css/123abc.css","dynamic","as","style"]])</script>"#
    );
    assert_eq!(parse(&page, "en").text, STORY);
    for bad in [
        page.replace("123abc.css", "123abc.js"),
        page.replace("123abc.css", "../123abc.css"),
        page.replace("123abc.css", "123abc.css?x=1"),
        page.replace("dynamic", "custom"),
        page.replace("\"style\"", "\"script\""),
        page.replace("id=\"P:3\"", "id=\"P:9\""),
        page.replace("$RS(\"S:6\",\"P:6\")", ""),
        page.replace("<main>", "<main class='paywall'>"),
    ] {
        assert_eq!(parse(&bad, "en").text, "", "{bad}");
    }
}
