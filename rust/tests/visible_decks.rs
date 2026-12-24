use emalpha_newspaper::parse;
const LEAD: &str = "An independent group now has the only remaining candidates in the election.";
const BODY: &str =
    "The new coalition includes a number of groups that met in the capital last week.";
const TITLE: &str = "Coalition announces final candidates";
#[test]
fn visible_editor_summary() {
    let html=format!("<meta property='og:description' content='{LEAD}'><div><div class='resume_article'><p>{LEAD}</p></div><img><article><p>{BODY}</p><p>{BODY}</p></article></div>");
    let t = parse(&html, "en").text;
    assert!(t.starts_with(LEAD) && t.contains(BODY));
    assert!(!parse(
        &html.replace("class='resume_article'", "hidden class='resume_article'"),
        "en"
    )
    .text
    .contains(LEAD));
}
#[test]
fn visible_subtitle_precedes_wall() {
    let html=format!("<meta property='og:description' content='{LEAD}'><div><span id='article-subtitle'>{LEAD}</span><div class='contents paywall'><p>{BODY}</p></div></div>");
    assert!(parse(&html, "en").text.contains(LEAD));
    assert!(!parse(&html.replace("<span", "<span hidden"), "en")
        .text
        .contains(LEAD));
}
#[test]
fn article_heading_adds_date() {
    let html=format!("<title>{TITLE}</title><meta property='og:title' content='{TITLE}'><main><div><h1 class='article-heading' id='content'>{LEAD} First since 1945</h1></div><p>{BODY}</p><p>{BODY}</p></main>");
    assert!(parse(&html, "en").text.contains("1945"));
    assert!(!parse(&html.replace("<h1", "<h1 hidden"), "en")
        .text
        .contains("1945"));
}
#[test]
fn hidden_locked_preview_stays_hidden() {
    let html=format!("<meta property='og:description' content='{LEAD}'><article class='article_random locked_random'><header><div class='lead_test'><p data-wp-block='core/paragraph'>{LEAD}</p></div></header><div class='body_test'><p data-wp-block='core/paragraph'>{BODY}</p><span class='spinner_example' role='status'></span></div></article>");
    assert!(!parse(&format!("<div hidden>{html}</div>"), "en")
        .text
        .contains(BODY));
    assert!(!parse(
        &html.replace("class='body_test'", "hidden class='body_test'"),
        "en"
    )
    .text
    .contains(BODY));
}
#[test]
fn gallery_retains_its_editorial_paragraphs() {
    let html=format!("<meta property='og:description' content='{LEAD}'><div class='news-content__inf'><h2>{LEAD}</h2></div>{}",(1..=3).map(|i|format!("<figure><div class='gallery-image'><figcaption><div class='gallery-image__text'><p>{i}. {BODY}</p></div></figcaption></div></figure>")).collect::<String>());
    let t = parse(&html, "en").text;
    assert!(t.contains("3. The new") && t.contains(LEAD));
    assert!(!parse(&html.replace("<figure", "<figure hidden"), "en")
        .text
        .contains(BODY));
}
