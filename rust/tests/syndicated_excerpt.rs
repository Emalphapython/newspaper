use emalpha_newspaper::parse;
const REPORT:&str="The central bank reported a moderate rise in the annual growth rate for industrial production in October. The monthly change was -0.1%, down from the previous month ...";
fn page() -> String {
    format!("<meta property='og:title' content='Industrial production data for October'><meta property='og:description' content='{REPORT}'><div id='content' class='site__content site__content--sidebar sidebar'><ul data-index='main'><li class='news__article'><h1>Industrial production data for October</h1><div><p><a data-story-source='source.example' href='https://source.example/report'>From source.example</a></p><p class='news__copy'>{REPORT} <span>(<small><a href='https://source.example/report'>full story</a></small>)</span></p></div></li></ul></div>")
}
#[test]
fn public_syndicated_copy_omits_the_outbound_prompt() {
    assert_eq!(parse(&page(), "en").text, REPORT);
}
#[test]
fn never_lift_a_hidden_or_unrelated_item() {
    for page in [
        page().replace("data-index='main'", "data-index='related'"),
        page().replace("<div>", "<div hidden>"),
        page().replace("content='The central", "content='Another central"),
        page().replace("<h1>", "<h1>Other "),
    ] {
        assert!(parse(&page, "en").text.is_empty());
    }
}
