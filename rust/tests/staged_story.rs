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

fn outlined_story() -> String {
    let section = |id, title, a, b| {
        format!("<div id='{id}'><div><h2>{title}</h2></div><div><div><p>{a}</p><p>{b}</p></div></div></div>")
    };
    format!(
        "<meta property='og:type' content='article'><main><h1>Parliament debates rural investment</h1>
        <div><div><a>Spending</a><a>Future investment</a></div></div>
        <div>{}{}<div><p>Other stories</p></div></div></main>",
        section(7, "Spending", A, B),
        section(8, "Future investment", C, D)
    )
}

#[test]
fn sections_listed_in_the_same_outline_share_a_story() {
    let html = outlined_story();
    let text = parse(&html, "en").text;
    for paragraph in [A, B, C, D] {
        assert!(text.contains(paragraph), "{text}");
    }
    assert!(!text.contains("Other stories"));
    let anchors = html.replace("<a>Spending", "<a href='#7'>Spending");
    assert_eq!(parse(&anchors, "en").text, text);
    let hidden = parse(&html.replace("id='8'", "hidden id='8'"), "en").text;
    assert!(hidden.contains(A) && !hidden.contains(C), "{hidden}");
}

#[test]
fn a_conflicting_outline_or_section_keeps_panels_separate() {
    let html = outlined_story();
    for candidate in [
        html.replace("<a>", "<a href='/other'>"),
        html.replace("<a>Spending", "<a>Other"),
        html.replace("<a>Spending", "<a href='#8'>Spending"),
        html.replace("content='article'", "content='website'"),
        html.replace("id='7'", "id='7' data-private='true'"),
        html.replace("id='7'", "id='7' data-status='deleted'"),
    ] {
        let text = parse(&candidate, "en").text;
        assert!(!(text.contains(A) && text.contains(D)), "{text}");
    }
}
