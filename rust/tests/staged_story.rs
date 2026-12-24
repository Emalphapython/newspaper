use emalpha_newspaper::parse;
const A:&str="If talking about deficits were a sport, the finance minister would certainly be a leading contender for the national championship.";
const B:&str="The government now proposes to increase public spending on the development of the rural economy by five percent this year.";
const C:&str="Over the next decade the country will have to invest more than ten billion dollars in modern transport and affordable housing.";
const D:&str="The decision is expected to have a significant effect on the growth of local businesses and opportunities for foreign investors.";
#[test]
fn numbered_article_stages() {
    let stage = |n, a, b| {
        format!("<div data-article-body-stage='{n}'><div><div><div><p>{a}</p><p>{b}</p></div></div></div></div>")
    };
    let html = format!(
        "<article><div><div>{}{}</div></div></article>",
        stage(0, A, B),
        stage(1, C, D)
    );
    let out = parse(&html, "en").text;
    assert!(out.contains(A) && out.contains(D), "{out}");
    assert!(!parse(
        &html.replace(
            "data-article-body-stage='1'",
            "hidden data-article-body-stage='1'"
        ),
        "en"
    )
    .text
    .contains(C));
}
#[test]
fn editorial_grid_sections() {
    let section = |a, b| {
        format!("<div class='section container responsivegrid'><div class='cmp-container'><div><div><div><div><div><div><header class='experiencefragment'><p>Subscribe to the latest economic insights from our team of expert commentators today.</p></header><div class='cmp-text'><p>{a}</p><p>{b}</p></div></div></div></div></div></div></div></div></div>")
    };
    let html=format!("<body class='page-article'><main><div class='cmp-container'><div class='secondary container responsivegrid'><div class='cmp-container'>{}{}</div></div></div></main></body>",section(A,B),section(C,D));
    let out = parse(&html, "en").text;
    assert!(out.contains(A) && out.contains(D), "{out}");
    assert!(!out.contains("Subscribe"));
}
#[test]
fn public_opening_before_hidden_continuation() {
    let html=format!("<div class='sc__container'><p class='sc__first-paragraph'>{A}</p><div></div><div class='paywall' style='display:none;visibility:hidden'><section><p>{B}</p></section></div></div><div><p>{C}</p><p>{D}</p></div>");
    assert_eq!(parse(&html, "en").text, A);
}
