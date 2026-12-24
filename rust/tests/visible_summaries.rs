use emalpha_newspaper::parse;

const A: &str = "The city will now let all residents vote on the proposed new rail line.";
const B: &str =
    "The government will spend an additional billion dollars on the project in the coming year.";
#[test]
fn visible_summary_precedes_body() {
    for lead in ["<p class=p1-intro>LEAD</p>","<div class=article-lead><p>LEAD</p></div>","<div class=excerpt>LEAD</div>", "<section data-column><div><h2 title='Das Wichtigste in Kürze'></h2></div><ul><li><div>LEAD</div></li></ul></section>"] {
let html=format!("<article class=singular-post><header><div>{}</div></header><div itemprop=articleBody><p>{B}</p><p>{B}</p></div></article>",lead.replace("LEAD",A));
assert_eq!(parse(&html,"en").text,format!("{A}\n\n{B}\n\n{B}"),"{lead}");
}
}
#[test]
fn dated_linked_subject() {
    let html=format!("<article><div itemprop=articleBody><p>The 2024 <a href='/'>decision by the board of the national transport agency</a> was clear.</p><p>{B}</p><p>{B}</p></div></article>");
    assert_eq!(parse(&html,"en").text,format!("The 2024 decision by the board of the national transport agency was clear.\n\n{B}\n\n{B}"));
}
#[test]
fn summary_aside() {
    let html=format!("<div class=post_content><p>{B}</p><aside class=rcwtv-summary-box><ul><li>{A}</li></ul></aside><aside><p>{A}</p></aside><p>{B}</p></div>");
    assert_eq!(parse(&html, "en").text, format!("{B}\n\n{A}\n\n{B}"));
}
#[test]
fn visible_preview_before_subscription() {
    for prompt in ["js-article-login", "article-paywall__unpaid"] {
        let html=format!("<article><div class=article-body><p>{A}</p></div><div class={prompt}><p>{B}</p><p>{B}</p></div><div hidden><p>{B}</p></div></article>");
        assert_eq!(parse(&html, "en").text, A);
    }
}

#[test]
fn public_deck_matches_published_description_even_on_subscription_pages() {
    let html = format!(
        r#"<title>City rail project</title>
        <script type="application/ld+json">{{"@type":"NewsArticle","headline":"City rail project","description":"{A} {B}","isAccessibleForFree":false}}</script>
        <body><!--$?--><template id="B:1"></template><div hidden id="S:2">
        <article><h1>City rail project</h1><div class="text-xl font-reading">{A} {B}</div><div class="paywall">Members only</div></article></div><script>$RC("B:1","S:2")</script>"#
    );
    assert_eq!(parse(&html, "en").text, format!("{A} {B}"));
    for bad in [
        html.replace("class=\"text-xl", "hidden class=\"text-xl"),
        html.replace("class=\"text-xl", "class=\"paywall text-xl"),
        html.replace("$RC(", "$INVALID("),
        html.replace("<!--$?-->", "<section class='paywall'><!--$?-->")
            .replace("</template>", "</template></section>"),
        html.replacen(A, "Other lead", 1),
    ] {
        assert!(!parse(&bad, "en").text.contains(A));
    }
}

#[test]
fn single_microdata_body_needs_independent_page_identity_and_opening() {
    use emalpha_newspaper::parse_with_url;
    let url = "https://example.org/articles/57";
    let page = format!(
        r#"<html><head><title>City rail project</title>
        <meta property="og:type" content="article"><meta property="og:title" content="City rail project">
        <meta property="og:url" content="{url}"><meta property="og:description" content="{A}...">
        <div style="display:none" itemprop="articleBody">{A} {B} {B} {B}</div>
        <link rel="canonical" href="{url}"></head><body><div id="content"></div></body></html>"#
    );
    let text = |s: &str| parse_with_url(s, url, "en").text;
    assert_eq!(text(&page), format!("{A} {B} {B} {B}"));
    for bad in [
        page.replace("/57", "/51"),
        page.replacen(A, "Other opening", 1),
        format!("{page}<div itemprop='articleBody'>Other</div>"),
        format!("{page}<div class='paywall'></div>"),
        format!("{page}<script>{{\"isPaid\":true}}</script>"),
        format!("{page}<meta name='access' content='paid'>"),
        format!("{page}<meta property='og:url' content='/other'>"),
        format!("{page}<link rel='canonical' href='/other'>"),
        format!("{page}<meta itemprop='isAccessibleForFree' content='false'>"),
        format!("{page}<script>{{\"requiresSubscription\":true}}</script>"),
        page.replace("style=\"display:none\"", "hidden"),
        format!(
            "{page}<script type='application/ld+json'>{{\"isAccessibleForFree\":false}}</script>"
        ),
    ] {
        assert!(text(&bad).is_empty());
    }
}
