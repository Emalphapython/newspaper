use emalpha_newspaper::parse;
#[test]
fn linked_reporting_before_the_first_scored_paragraph() {
    let lead="<p class='prose'><a href='/trade'>Mexico and the United States are negotiating a reduction in the tariffs</a> on exports, especially under <a href='/law'>sections 232 and 301 of US legislation</a>, following the G20 talks, said <a href='/minister'>the Mexican secretary of the economy</a>.</p>";
    let body="<p class='prose'>The minister explained that the discussion was now about exceptions to the agreement.</p><p class='prose'>The government will resume the talks with senior officials next week.</p>";
    let page = format!("<article class='article-body'>{lead}{body}</article>");
    assert!(parse(&page, "en").text.contains("G20 talks"));
    assert!(!parse(
        &page.replace("class='prose'><a", "class='related'><a"),
        "en"
    )
    .text
    .contains("G20 talks"));
}
