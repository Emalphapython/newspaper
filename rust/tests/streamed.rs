use emalpha_newspaper::parse;

const STORY: &str = "The park will reopen in the spring after the council repairs the bridge.";

#[test]
fn completed_stream_segment_supplies_missing_story() {
    let html = format!(
        r#"<body><!--$?--><template id="B:1"></template><div hidden id="S:2"><article><p>{STORY}</p><p hidden>Unrelated hidden text that should never be included.</p></article></div><script>$RC("B:1","S:2")</script>"#
    );
    assert_eq!(parse(&html, "en").text, STORY);
    for removed in [r#"id="B:1""#, r#"id="S:2""#, r#"$RC("B:1","S:2")"#] {
        assert_eq!(parse(&html.replace(removed, ""), "en").text, "");
    }
}

#[test]
fn streamed_content_respects_visibility_and_existing_body() {
    let streamed = format!(
        r#"<body><!--$?--><template id="B:a"></template><div hidden id="S:a"><p>{STORY}</p></div><script>$RC("B:a","S:a")</script>"#
    );
    for marker in [
        r#"<meta property="og:type" content="book">"#,
        r#"<script type="application/ld+json">{"isAccessibleForFree":false}</script>"#,
        r#"<div class="paywall"></div>"#,
    ] {
        assert_eq!(parse(&format!("{marker}{streamed}"), "en").text, "");
    }
    for invalid in [
        streamed.replace("<!--$?-->", ""),
        streamed.replace("<script>", "<script type='application/json'>"),
        streamed.replace("div hidden", "div aria-hidden='true' hidden"),
        streamed.replace("$RC(", "// $RC("),
    ] {
        assert_eq!(parse(&invalid, "en").text, "");
    }
    let visible = "The story on the front page should still appear in the paper.";
    assert_eq!(
        parse(
            &format!("{streamed}<article><p>{visible}</p></article>"),
            "en"
        )
        .text,
        visible
    );
}

#[test]
fn nested_boundary_requires_both_completions() {
    let html = format!(
        r#"<body><!--$?--><template id="B:0"></template>
        <div hidden id="S:0"><!--$?--><template id="B:1"></template></div>
        <script>$RC("B:0","S:0")</script>
        <div hidden id="S:1"><p>{STORY}</p></div>
        <script>$RC("B:1","S:1")</script>"#
    );
    assert_eq!(parse(&html, "en").text, STORY);
    for invalid in [
        html.replace(r#"$RC("B:0","S:0")"#, ""),
        html.replace(r#"$RC("B:1","S:1")"#, ""),
        html.replace(
            r#"hidden id="S:0""#,
            r#"hidden aria-hidden="true" id="S:0""#,
        ),
    ] {
        assert!(parse(&invalid, "en").text.is_empty());
    }
}

#[test]
fn subsegments_require_a_completed_parent_and_matching_placeholder() {
    let html = format!(
        r#"<body><!--$?--><template id="B:0"></template>
      <div hidden id="S:0"><article><template id="P:1"></template></article></div>
      <div hidden id="S:1"><div><template id="P:2"></template></div></div>
      <script>$RS("S:1","P:1")</script>
      <div hidden id="S:2"><p>{STORY}</p></div>
      <script>$RS("S:2","P:2")</script>
      <script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(parse(&html, "en").text, STORY);
    for invalid in [
        html.replace(r#"$RC("B:0","S:0")"#, ""),
        html.replace(r#"$RS("S:1","P:1")"#, ""),
        html.replace("id=\"P:2\"", "id=\"P:9\""),
        html.replace("<article>", "<article aria-hidden='true'>"),
        html.replace("$RS(", "// $RS("),
        html.replace("<article>", "<article class='paywall'>"),
    ] {
        assert_eq!(parse(&invalid, "en").text, "");
    }
}

#[test]
fn streamed_story_may_have_generic_site_metadata_but_needs_body_evidence() {
    let page = format!(
        r#"<meta property="og:type" content="website"><body>
        <!--$?--><template id="B:0"></template><div hidden id="S:0"><h1>Park news</h1>
        <div class="o-article__content-wrapper"><p>{STORY}</p><p>The developer will pay a premium for the additional work required by the agreement.</p></div></div>
        <script>$RC=function(b,c){{}};$RC("B:0","S:0")</script>"#
    );
    assert!(parse(&page, "en").text.starts_with(STORY));
    for bad in [
        page.replace("o-article__content-wrapper", "cards"),
        page.replace("<body>", "<body class='premium'>"),
        page.replace("website", "book"),
        page.replace(
            "<body>",
            r#"<script>{"isAccessibleForFree":false}</script><body>"#,
        ),
    ] {
        assert_eq!(parse(&bad, "en").text, "");
    }
}

#[test]
fn source_credit_and_infinite_feed_cannot_supply_a_missing_story() {
    let page = format!(
        r#"<body><!--$?--><template id="B:0"></template>
        <div hidden id="S:0"><template id="P:1"></template></div>
        <div hidden id="S:1"><p>Source: Daily News</p><div class="layout_infiniteList"><article><p>{STORY}</p></article></div></div>
        <script>$RS("S:1","P:1")</script><script>$RC("B:0","S:0")</script>"#
    );
    assert!(parse(&page, "en").text.is_empty());
}

#[test]
fn streamed_list_and_open_article_reader_exclude_other_panels() {
    let second =
        "The council will send local residents a revised timetable after it meets on Monday.";
    let page = format!(
        r#"<meta property="og:type" content="website"><body><!--$?--><template id="B:0"></template>
        <div hidden id="S:0"><div class="o-article__content-wrapper"><ul><li>{STORY}</li><li>{second}</li></ul>
        <div class="accordion-wrapper"><p>Frequently asked questions about an unrelated service and its pricing.</p></div></div></div>
        <script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(parse(&page, "en").text, format!("{STORY}\n\n{second}"));
    let reader = format!(
        r#"<body><!--$?--><template id="B:0"></template>
        <div hidden id="S:0"><aside class="news-reader" role="dialog" data-state="open">
        <article class="news-reader__body"><p>{STORY}</p></article></aside></div>
        <script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(parse(&reader, "en").text, STORY);
    for bad in [
        reader.replace("open", "closed"),
        reader.replace("news-reader__body", "ad"),
        reader.replace("aside class", "aside aria-hidden='true' class"),
    ] {
        assert!(parse(&bad, "en").text.is_empty());
    }
}

#[test]
fn completion_does_not_override_access_flags_or_unrelated_hidden_markup() {
    let html = format!(
        r#"<!--$?--><template id="B:0"></template><div hidden id="S:0"><p>{STORY}</p></div><script>$RC("B:0","S:0")</script>"#
    );
    for marker in [
        r#"<meta name="premium" content="true">"#,
        r#"<div data-premium="1"></div>"#,
        r#"<div data-access="premium"></div>"#,
        "<script>{\"isAccessibleForFree\":\n false}</script>",
        "<script>{\"isPremium\":\n true}</script>",
        r#"<meta property="og:type" content="website"><div hidden class="c-article-container"><p>A separate page teaser with a long paragraph should never serve as evidence for the content of a completed article on another page.</p></div>"#,
        r#"<div hidden id="S:0"><p>A competing version of the same segment.</p></div>"#,
    ] {
        assert!(
            parse(&format!("{marker}{html}"), "en").text.is_empty(),
            "{marker}"
        );
    }
}

#[test]
fn subsegments_are_read_in_slot_order() {
    let html = format!(
        r#"<body><!--$?--><template id="B:0"></template>
 <div hidden id="S:0"><article itemprop="articleBody"><template id="P:2"></template><template id="P:1"></template></article></div>
 <div hidden id="S:1"><p>{STORY}</p></div><script>$RS("S:1","P:1")</script>
 <div hidden id="S:2"><p>The bridge is closed to all traffic until the repairs are complete.</p></div><script>$RS("S:2","P:2")</script>
 <script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("The bridge is closed to all traffic until the repairs are complete.\n\n{STORY}")
    );
}

#[test]
fn website_evidence_can_arrive_in_a_later_slot() {
    let page = format!(
        r#"<meta property="og:type" content="website"><body><!--$?--><template id="B:0"></template>
      <div hidden id="S:0"><div class="c-article-container"><template id="P:1"></template></div></div>
      <div hidden id="S:1"><p>{STORY}</p><p>Residents will receive a notice in the mail when work resumes on the bridge.</p></div>
      <script>$RS("S:1","P:1")</script><script>$RC("B:0","S:0")</script>"#
    );
    assert!(parse(&page, "en").text.starts_with(STORY));
    assert!(parse(&page.replace("P:1\")", "P:2\")"), "en")
        .text
        .is_empty());
}

#[test]
fn streamed_video_requires_matching_description() {
    let page = format!(
        r#"<meta property="og:type" content="video.other"><meta property="og:description" content="{STORY}"><body><!--$?--><template id="B:0"></template><div hidden id="S:0"><p>{STORY}</p></div><script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(parse(&page, "en").text, STORY);
    assert!(parse(&page.replace("og:description", "unrelated"), "en")
        .text
        .is_empty());
}

#[test]
fn generic_website_can_corroborate_a_long_streamed_main_story() {
    let lead = STORY.repeat(2);
    let page = format!(
        r#"<meta property="og:type" content="website"><meta property="og:description" content="{lead}"><body><!--$?--><template id="B:0"></template><div hidden id="S:0"><main><h1>Bridge news</h1><div class="prose"><p>{lead}</p><p>{STORY}</p></div></main></div><script>$RC("B:0","S:0")</script>"#
    );
    assert!(parse(&page, "en").text.starts_with(&lead));
    assert!(parse(&page.replace("og:description", "other"), "en")
        .text
        .is_empty());
}

#[test]
fn completed_boundary_replaces_only_its_own_loading_article() {
    let loader = "Article is loading. Please wait a few moments while we retrieve the latest version of the story.";
    let opening =
        "The city council approved the construction of two new hospitals in the northern district.";
    let closing = "Funding for both hospitals will come from the provincial government's infrastructure program.";
    let page = format!(
        r#"<meta property="og:type" content="article"><body><!--$?--><template id="B:0"></template><article><p>{loader}</p></article><!--/$--><div hidden id="S:0"><article><p>{opening}</p><p>{closing}</p><p>The schools are still waiting for the central government to approve the renovations of their classrooms.</p></article></div><script>$RC("B:0","S:0")</script>"#
    );
    let body = parse(&page, "en").text;
    assert!(
        body.starts_with(opening) && body.contains(closing) && !body.contains(loader),
        "{body}"
    );
    assert_eq!(parse(&page.replace("<!--/$-->", ""), "en").text, loader);
    assert_eq!(parse(&page.replace("$RC", "$RX"), "en").text, loader);
}
