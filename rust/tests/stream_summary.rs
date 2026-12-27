use emalpha_newspaper::parse;
const LEAD: &str = "The council has voted to sell the plot to the local housing authority.";
const A:&str="The council voted to sell the land for 1.5 million dollars after a lengthy meeting on Monday night. The proceeds will be used for much needed public housing.";
const B:&str="The authority expects to start work on the new site in January and to finish the first phase before the end of next year.";
fn page(lead: &str, class: &str) -> String {
    format!(
        r#"<meta property="og:type" content="article"><body>{lead}<!--$?--><template id="B:1"></template><!--/$--><div hidden id="S:2"><div class="{class}"><p>{A}</p><p>{B}</p></div></div><script>$RC("B:1","S:2")</script>"#
    )
}
#[test]
fn complete_body_after_a_summary() {
    let lead = format!("<p>{LEAD}</p>");
    let html = page(&lead, "prose");
    assert!(parse(&html, "en").text.contains(&format!("{A}\n\n{B}")));
    for bad in [
        html.replace("$RC(", "// $RC("),
        html.replace("prose", "paywall"),
        html.replace("prose", "related"),
        html.replace("prose", "hidden-box\" aria-hidden=\"true"),
        format!(r#"{html}<script>{{"isLocked":true}}</script>"#),
    ] {
        assert_eq!(parse(&bad, "en").text, LEAD);
    }
}
#[test]
fn separate_article_cannot_displace_a_story() {
    let html = page(&format!("<article><p>{LEAD}</p></article>"), "prose");
    assert_eq!(parse(&html, "en").text, LEAD);
}

#[test]
fn a_completed_paragraph_obeys_the_same_story_boundary_as_a_text_div() {
    let page = format!(
        r#"<meta property="og:type" content="article"><body>
        <main><article><h1>Public housing plan for January</h1><p>{LEAD}</p>
        <!--$?--><template id="B:1"></template><!--/$--></article></main>
        <div class="ad-slot no-premium"></div>
        <div hidden id="S:1"><section><p>{A}</p><p>{B}</p></section></div>
        <script>$RC("B:1","S:1")</script></body>"#
    );
    assert_eq!(parse(&page, "en").text, format!("{A}\n\n{B}"));
    // A site-wide section label is not a competing story headline.
    let labelled = page.replace(
        "<main>",
        "<main><section><h1>Jelajahi Berita</h1></section>",
    );
    assert_eq!(parse(&labelled, "en").text, format!("{A}\n\n{B}"));
    let existing = page.replace("<div class=\"ad-slot no-premium\"></div>", "");
    for valid in [
        existing.replace("</body>", "<article hidden><h1>A related story</h1></article></body>"),
        existing.replace("<section>", "<section><h2><a href='#budget'>Budget details</a></h2>"),
        existing.replace("<article>", "<article itemid='https://example.org/story#article'>"),
        existing.replace("</body>", r#"<script type="application/ld+json">{"@type":"Event","status":"upcoming"}</script></body>"#),
    ] {
        assert_ne!(valid, existing);
        let text = parse(&valid, "en").text;
        assert!(text.contains(A) && text.contains(B), "{text}");
    }
    let unrelated = "The local team travelled to the coast in preparation for the opening match of the season next week.";
    for extra in [
        format!("<p><span data-status='draft'>{unrelated}</span></p>"),
        format!("<p data-visibility='private'>{unrelated}</p>"),
        format!("<section data-status='draft'><p>{unrelated}</p></section>"),
        format!("<p data-page-url='/different'>{unrelated}</p>"),
        format!("<section role='complementary'><p>{unrelated}</p></section>"),
    ] {
        for at in ["<section>", "</section>"] {
            let inserted = if at == "<section>" {
                format!("{at}{extra}")
            } else {
                format!("{extra}{at}")
            };
            let mixed = page.replace(at, &inserted);
            assert!(!parse(&mixed, "en").text.contains(unrelated));
        }
    }
    let redirected = page.replace(
        "<section>",
        &format!("<section><h2><a href='/other'>Other news</a></h2><p>{unrelated}</p>"),
    );
    for copy in [
        &redirected,
        &redirected.replace(&format!("<p>{LEAD}</p>"), ""),
    ] {
        assert!(!parse(copy, "en").text.contains(unrelated));
    }
    for other in [
        page.replace("hidden id=", "hidden data-visibility='private' id="),
        page.replace(
            "<!--$?-->",
            "<strong><a href='/other'>Other news</a></strong><!--$?-->",
        ),
        page.replace(
            "<section>",
            "<section><b><a href='/other'>Other news</a></b>",
        ),
        page.replace(
            "<!--$?-->",
            "<h2><a href='/other'>A related story</a></h2><!--$?-->",
        ),
        page.replace("<section>", "<article><section>")
            .replace("</section>", "</section></article>"),
        page.replace("<section>", "<section data-status='draft'>"),
        page.replace("<section>", "<section class='hidden'>"),
        page.replace("<article>", "<article class='hidden'>"),
        page.replace("<section>", "<section data-page-url='/another'>"),
        page.replace("<section>", "<section role='complementary'>"),
        page.replace("<section>", "<section><h1>Other news from the city</h1>"),
        page.replace(
            "<section>",
            "<section><h2><a href='/other'>Other news</a></h2>",
        ),
        page.replace("<section>", "<section><article><h1>Other news</h1>")
            .replace("</section>", "</article></section>"),
        page.replace("<section>", "<section inert>"),
        page.replace("<article>", "<article data-paid='true'>"),
        format!(
            r#"{page}<script type="application/ld+json">{{"@type":"NewsArticle","isDeleted":true}}</script>"#
        ),
    ] {
        assert!(!parse(&other, "en").text.contains(A), "{other}");
    }
}

#[test]
fn style_dependent_completion_requires_literal_resources() {
    let lead = format!("<p>{LEAD}</p>");
    let html = page(&lead, "prose").replace(
        r#"$RC("B:1","S:2")"#,
        r#"$RR("B:1","S:2",[["/_next/static/chunks/story.css","next"]])"#,
    );
    assert!(parse(&html, "en").text.contains(B));
    for bad in [
        html.replace("story.css", "story.js"),
        html.replace("$RR(", "// $RR("),
        html.replace("prose", "paywall"),
        html.replace(r#""next""#, "unknown()"),
    ] {
        assert_eq!(parse(&bad, "en").text, LEAD);
    }
}
#[test]
fn navigation_color_does_not_make_an_article_paid() {
    let lead = format!(
        "<a href='/subscribe' class='bg-premium hover:bg-premium-30'>Subscribe</a><p>{LEAD}</p>"
    );
    let html = page(&lead, "prose");
    assert!(parse(&html, "en").text.contains(B));
    assert_eq!(
        parse(&html.replace("bg-premium", "premium"), "en").text,
        LEAD
    );
}

#[test]
fn preserve_distinct_summary_identified_by_the_publisher() {
    let html = page(
        &format!("<meta property='og:description' content='{LEAD} | News'><p>{LEAD}</p>"),
        "prose",
    );
    assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{A}\n\n{B}"));
}
#[test]
fn separate_marked_body_cannot_be_overwritten() {
    for lead in [
        format!("<article><div>{LEAD}</div></article>"),
        format!("<div itemprop='articleBody'><p>{LEAD}</p></div>"),
    ] {
        assert_eq!(parse(&page(&lead, "prose"), "en").text, LEAD);
    }
}
#[test]
fn do_not_expand_locked_or_registration_only_text() {
    let lead = format!("<p>{LEAD}</p>");
    let html = page(&lead, "prose");
    for blocked in [
        format!(r#"{html}<script>{{"premium":"registration"}}</script>"#),
        html.replace("class=\"prose\"", "class=\"prose locked_xyz\""),
        format!(
            r#"{}<script>self.__next_f.push([1,"{{\"paywall\":{{\"eyebrow\":{{\"offers\":\"Subscribe\"}}}},\"accessLevel\":\"free\"}}"])</script>"#,
            html.replace("class=\"prose\"", "class=\"prose locked_xyz\"")
        ),
    ] {
        assert_eq!(parse(&blocked, "en").text, LEAD);
    }
}
#[test]
fn keep_visible_editorial_lead_even_if_metadata_wraps_lines() {
    let html = page(
        &format!("<meta property='og:description' content='{LEAD}\n | News'><p>{LEAD}</p>"),
        "prose",
    );
    assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{A}\n\n{B}"));
    let html=page(&format!("<p class='ds-article-lead'>{LEAD}</p><div><p>Photo by the editor of the local housing bulletin.</p></div>"),"prose");
    assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{A}\n\n{B}"));
}
#[test]
fn financial_reporting_about_premiums_is_not_a_registration_flag() {
    let html = page(&format!("<p>{LEAD}</p>"), "prose").replace(
        A,
        &format!("{A} Insurance premiums paid by the company fell."),
    );
    assert!(parse(&html, "en").text.contains(B));
}

#[test]
fn completed_article_can_use_plain_divs_as_paragraphs() {
    let page = format!(
        r#"<meta property="og:type" content="article"><main><p>{LEAD}</p>
        <!--$?--><template id="B:0"></template><!--/$--></main>
        <div hidden id="S:0"><template id="P:1"></template></div>
        <div hidden id="S:1"><article><h1>New housing</h1><section>
        <div>{A}</div><div><br></div><div>{B}</div></section></article></div>
        <script>$RS("S:1","P:1")</script><script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(parse(&page, "en").text, format!("{A}\n\n{B}"));
    for blocked in [
        page.replace("$RC(", "// $RC("),
        page.replace("$RS(", "// $RS("),
        page.replace("<section>", "<section class='paywall'>"),
        page.replace("<section>", "<section aria-hidden='true'>"),
        page.replace("<article>", "<article data-status='draft'>"),
        page.replace("<article>", "<article class='hidden'>"),
        format!(
            r#"{page}<script type="application/ld+json">{{"@type":"NewsArticle","isDeleted":true}}</script>"#
        ),
        page.replace("<article>", "<article class='related'>"),
        page.replace("<article>", "<article data-access='private'>"),
        page.replace("<section>", "<section hidden>"),
        page.replace(
            &format!("<p>{LEAD}</p>"),
            &format!("<article><p>{LEAD}</p></article>"),
        ),
        page.replace("article>", "aside>"),
        page.replace(&format!("<div>{B}</div>"), ""),
    ] {
        assert_eq!(parse(&blocked, "en").text, LEAD, "{blocked}");
    }
}
