use emalpha_newspaper::parse_with_url;

const URL: &str = "https://paper.example/shelters";
const HEAD: &str = "City to open six more public shelters next winter";
const LEAD: &str = "Councillors voted against the original proposal for ten sites after two neighborhoods withdrew on Tuesday. The new sites will provide 120 beds.";
const BODY: &str = "The council said the shelters would be available in the eastern districts throughout the winter. The local authority expects contractors to start installing new equipment in June and finish by autumn.";
const PAID: &str = "More interviews and the full breakdown of spending appear in the special edition sent to members.";

fn page() -> String {
    format!(
        r#"<title>{HEAD}</title><meta property="og:title" content="{HEAD}">
        <meta property="og:description" content="{LEAD}"><meta property="og:type" content="article">
        <meta property="og:url" content="{URL}">
        <script type="application/ld+json">{{"@type":"NewsArticle","headline":"{HEAD}",
        "mainEntityOfPage":{{"@id":"{URL}"}},"isAccessibleForFree":false,"hasPart":[
        {{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".edition"}}],
        "description":"{LEAD}","articleBody":"{BODY} {PAID}"}}</script>
        <main><div><article><div class="title"><h1>{HEAD}</h1></div>
        <div class="viewer-share-panel"><div class="buttons"><button>Share</button></div>
        <div class="column"><section><p>{LEAD}</p></section></div></div>
        </article></div><div><article><div class="body-text">{BODY}</div>
        <div hidden class="edition">{PAID}</div></article></div></main>"#
    )
}

fn text(html: &str) -> String {
    parse_with_url(html, URL, "en").text
}

#[test]
fn the_visible_intro_precedes_only_the_selected_public_body() {
    let html = page();
    let expected = format!("{LEAD}\n\n{BODY}");
    for page in [
        html.clone(),
        html.replace("viewer-share-panel", "column")
            .replace("column", "group"),
        html.replace("class=\"viewer-share-panel\"", "")
            .replace("class=\"column\"", ""),
        html.replace("viewer-share-panel", "share")
            .replace("class=\"title\"", "class=\"title title--premium\""),
        html.replace(
            &format!("<title>{HEAD}"),
            "<title>Mayor sets schedule for shelter openings",
        )
        .replace(
            &format!("content=\"{HEAD}\""),
            "content=\"New shelter schedule announced\"",
        ),
    ] {
        assert_eq!(text(&page), expected);
    }
}

#[test]
fn both_fields_must_belong_to_the_visible_report() {
    let html = page();
    for (from, to) in [
        ("<h1>", "<h1>Other "),
        ("<h1>", "<h1 hidden>"),
        ("<main>", "<h1>Other story</h1><main>"),
        ("<section>", "<h2>Another story</h2><section>"),
        ("<section>", "<section class='related'>"),
        ("<section>", "<section data-story-url='/other'>"),
        ("<section>", "<section role='button'>"),
        ("<section>", "<section data-private='true'>"),
        ("<section>", "<section class='edition'>"),
        ("<p>", "<p hidden>"),
        ("<p>", "<p>Other "),
        ("<p>", "<p><span hidden></span>"),
        ("<p>", "<p data-access='paid'>"),
        ("<p>", "<p style='display:none'>"),
        ("<p>", "<p aria-hidden='true'>"),
        ("<p>", "<p>More on this story</p><p>"),
        (
            "<div class=\"viewer-share",
            "<div hidden class=\"viewer-share",
        ),
        ("viewer-share-panel", "related-share"),
        ("viewer-share-panel", "hidden-share"),
        ("<section>", "<section role='article'>"),
        (
            "<section>",
            "<section itemtype='https://schema.org/NewsArticle'>",
        ),
        ("<section>", "<section data-post-url='/other'>"),
        ("<h1>", "<h1 data-visible='false'>"),
        (
            "<main>",
            r#"<script type='application/ld+json'>{"@type":"NewsArticle"}</script><main>"#,
        ),
        (
            "\"headline\":",
            r#""@id":"https://paper.example/others#article","headline":"#,
        ),
        ("\"@id\":\"", "\"@id\":\"https://other.example/"),
        ("\"articleBody\":\"", "\"articleBody\":\"Different "),
        ("\"description\":\"", "\"description\":\"Different "),
        ("og:description", "other:description"),
        ("og:url", "other:url"),
        ("<main>", "<meta name='access' content='paid'><main>"),
        ("\"headline\":", "\"isDraft\":true,\"headline\":"),
    ] {
        assert!(html.contains(from));
        let result = text(&html.replacen(from, to, 1));
        assert!(
            !result.contains(LEAD) && !result.contains(PAID),
            "{to} => {result}"
        );
    }
    assert!(!parse_with_url(&html, "https://paper.example/other", "en")
        .text
        .contains(LEAD));
}
