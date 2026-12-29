use emalpha_newspaper::parse_with_url;

const URL: &str = "https://paper.example/harvest";
const SOCIAL: &str = "Why grain prices fell during the winter";
const HEADING: &str = "New harvest raises wheat supply and lowers prices";
const LEAD: &str =
    "Farmers have finished the largest wheat harvest in a decade despite the late start.";
const OPEN: &str =
    "Local growers brought an extra fifteen thousand tonnes of wheat to market in July.";
const MAIN: &str = "The ministry said that prices in the north of the country had fallen for the third month in a row. The decline was the steepest since the expansion of the regional rail network five years ago.";
const END: &str = "The authority now expects an annual drop of 45 percent in the price of wheat.";

fn story() -> String {
    let block = |s: &str| {
        format!("<div><div><div class='paragraph-wrapper'><div class='paragraph text-paragraph'><div>{s}</div></div></div></div></div>")
    };
    format!(
        r#"<title>{SOCIAL}</title><meta property="og:title" content="{SOCIAL}">
        <meta property="og:description" content="{LEAD}"><meta property="og:type" content="article">
        <meta property="og:url" content="{URL}"><link rel="canonical" href="{URL}">
        <script type="application/ld+json">{{"@type":"NewsArticle","url":"{URL}","mainEntityOfPage":"{URL}",
        "headline":"{HEADING}","alternativeHeadline":"{SOCIAL}","description":"{LEAD}",
        "isAccessibleForFree":true}}</script>
        <div class="article-detail"><h1><span>{HEADING}</span></h1>
        <div class="article-lead"><p>{LEAD}</p></div><div class="article-body">{}{}{}</div></div>"#,
        block(&format!("<p>{OPEN}</p>")),
        block(&format!("<h2>Grain supply</h2><p>{MAIN}</p>")),
        block(&format!("<p>{END}</p>"))
    )
}

#[test]
fn publisher_links_the_visible_headline_to_its_social_title() {
    let article = parse_with_url(&story(), URL, "en");
    assert_eq!(article.title, SOCIAL);
    assert_eq!(article.text, [OPEN, "Grain supply", MAIN, END].join("\n\n"));
}

#[test]
fn a_schema_identifier_can_be_distinct_from_a_report_permalink() {
    for (id, expected) in [
        ("https://paper.example/#/schema/NewsArticle/38ac03", true),
        ("https://paper.example/harvest#article", true),
        ("https://paper.example/other#article", false),
        ("/other#article", false),
        ("https://paper.example/harvest?edition=old#item", false),
    ] {
        let page = story().replace("\"@type\":", &format!("\"@id\":\"{id}\",\"@type\":"));
        let text = parse_with_url(&page, URL, "en").text;
        let expanded = [OPEN, "Grain supply", MAIN, END].join("\n\n");
        let selected = format!("Grain supply\n\n{MAIN}");
        assert_eq!(text, if expected { expanded } else { selected }, "{id}");
    }
}

#[test]
fn a_second_story_can_reuse_the_same_paragraph_wrappers() {
    let raw = story();
    let body = raw.strip_suffix("</div></div>").unwrap();
    let other = "The region will restore the passenger ferry service in June after the strike.";
    let block = format!("<div class='text-paragraph'><p>{other}</p></div>");
    for card in [
        format!("<h2><a href='/other'>Ferry service</a></h2>{block}"),
        format!("<h4><a href='/other'>Ferry service</a></h4>{block}"),
        format!("<section role='article'>{block}</section>"),
        format!("<section itemscope itemtype='https://schema.org/NewsArticle'>{block}</section>"),
        format!("<section itemscope itemtype='https://schema.org/ReportageNewsArticle'>{block}</section>"),
        format!("<div data-post-url='/other'>{block}</div>"),
        format!("<div class='text-paragraph'><p>Read more <a href='/other'>{other}</a>.</p></div>"),
        format!("<div class='text-paragraph'><p><a rel='bookmark' href='/other'>Ferry service</a> {other}</p></div>"),
        format!("<a href='/other' rel='bookmark'>{block}</a>"),
        format!("<div class='text-paragraph'><p><a href='/other'>{other}</a></p></div>"),
    ] {
        let page = format!("{body}{card}</div></div>");
        let text = parse_with_url(&page, URL, "en").text;
        assert_eq!(text, format!("Grain supply\n\n{MAIN}"), "{card}");
    }
}

#[test]
fn a_partial_paragraph_from_another_selection_is_not_an_anchor() {
    let page = story().replace("<h2>Grain supply</h2>", "").replace(
        MAIN,
        &format!("The ministry withdrew this statement. {MAIN}"),
    );
    let html = format!("{page}<article><p>{MAIN}</p></article>");
    assert_eq!(parse_with_url(&html, URL, "en").text, MAIN);
}

#[test]
fn edits_and_separate_figures_cannot_create_a_new_number() {
    for figure in [
        "<del>45</del>5",
        "<span style='text-decoration:line-through'>45</span>5",
        "4<sup>5</sup>",
        "4<span>5</span>",
        "4<br>5",
    ] {
        let page = story().replace("45 percent", &format!("{figure} percent"));
        let body = parse_with_url(&page, URL, "en").text;
        assert_eq!(body, format!("Grain supply\n\n{MAIN}"), "{figure}");
    }
}

#[test]
fn conflicting_metadata_or_ownership_cannot_expand_a_selection() {
    let page = story();
    let expected = format!("Grain supply\n\n{MAIN}");
    for (find, change) in [
        ("alternativeHeadline", "alternateName"),
        (
            "alternativeHeadline\":\"",
            "alternativeHeadline\":\"Unrelated ",
        ),
        ("New harvest raises", "Other harvest raises"),
        (
            "mainEntityOfPage\":\"",
            "mainEntityOfPage\":\"https://elsewhere.example/",
        ),
        ("href=\"", "href=\"https://elsewhere.example/"),
        (
            "<title>",
            "<meta property='og:title' content='Other subject'><title>",
        ),
        (
            "<title>",
            "<script type='application/ld+json'>{\"@type\":\"NewsArticle\"}</script><title>",
        ),
        ("isAccessibleForFree\":true", "isAccessibleForFree\":false"),
        (
            "isAccessibleForFree\":true",
            "isAccessibleForFree\":true,\"isPublished\":false",
        ),
        ("<p>Farmers", "<p>Unrelated. Farmers"),
        (
            "class=\"article-detail\"",
            "class=\"article-detail\" data-post-url='/other'",
        ),
        (
            "<p>The authority",
            "<p data-story-url='/other'>The authority",
        ),
        ("<p>The authority", "<p data-access='paid'>The authority"),
        (
            "<p>The authority",
            "<h2><a href='/other'>More news</a></h2><p>The authority",
        ),
        ("<p>The authority", "<p><span hidden>The authority</span>"),
    ] {
        assert!(page.contains(find), "{find}");
        let result = parse_with_url(&page.replacen(find, change, 1), URL, "en");
        assert_eq!(result.text, expected, "{change}");
    }
    for url in ["", "https://paper.example/unrelated"] {
        assert_eq!(parse_with_url(&page, url, "en").text, expected, "{url}");
    }
}

#[test]
fn inline_sources_are_visible_and_hidden_paragraphs_stay_out() {
    let linked = story().replace("tonnes of wheat", "<a href='/data'>tonnes</a> of wheat");
    for attr in ["hidden", "data-private='true'", "aria-hidden='true'"] {
        let page = linked.replace("<p>The authority", &format!("<p {attr}>The authority"));
        let article = parse_with_url(&page, URL, "en");
        assert_eq!(
            article.text,
            [OPEN, "Grain supply", MAIN].join("\n\n"),
            "{attr}"
        );
    }
}
