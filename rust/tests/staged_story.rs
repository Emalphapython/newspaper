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

fn feature_column() -> String {
    let panel = |body: &str| {
        format!(
            "<div class='feature__row'><div class='feature__item'><div>{body}</div></div></div>"
        )
    };
    format!("<main><section><h1>Public spending plans</h1></section>
        <section><div class='feature'><div><div class='feature__content'>
        {}{}{}{}{}{}{}
        </div></div></div></section>
        <section><h2>Other stories</h2><p>Local weather is improving after a spell of very heavy rain last week.</p></section></main>",
        panel(&format!("<p>{A}</p>")),panel("<h2>Rural demand</h2>"),
        panel("<figure><img src='farms.jpg'></figure>"),panel(&format!("<p>{B}</p>")),
        panel("<h2>Transport investment</h2>"),
        panel(&format!("<p>{C}</p>")),panel(&format!("<p>{D}</p>")))
}

#[test]
fn split_feature_keeps_visible_sections_but_not_neighboring_stories() {
    let page = feature_column();
    let text = parse(&page, "en").text;
    for detail in [A, "Rural demand", B, "Transport investment", C, D] {
        assert!(text.contains(detail), "{detail}: {text}");
    }
    assert!(!text.contains("Local weather"));
    for attr in [
        "hidden",
        "aria-hidden='true'",
        "data-access='paid'",
        "class='related'",
    ] {
        let variant = page.replace(&format!("<div><p>{B}"), &format!("<div {attr}><p>{B}"));
        let text = parse(&variant, "en").text;
        assert!(
            text.contains(A) && text.contains(D) && !text.contains(B),
            "{attr} {text}"
        );
    }
}

#[test]
fn separate_cards_do_not_become_one_feature() {
    let page = feature_column();
    for variant in [
        page.replace("<h1>Public spending plans</h1>", "<h2>Other stories</h2>"),
        page.replace("<h1>", "<h1 hidden>"),
        page.replace("feature__item", "other__item"),
        page.replace("<h2>", "<h2><a href='/other'>")
            .replace("</h2>", "</a></h2>"),
    ] {
        let text = parse(&variant, "en").text;
        assert!(!(text.contains(A) && text.contains(D)), "{text}");
    }
}

#[test]
fn disputed_panels_do_not_extend_a_feature() {
    let page = feature_column();
    for attr in [
        "data-private='true'",
        "data-status='deleted'",
        "role='complementary'",
        "class='paywall'",
    ] {
        let html = page.replace(&format!("<p>{B}"), &format!("<p {attr}>{B}"));
        let text = parse(&html, "en").text;
        assert!(!text.contains(B), "{attr} {text}");
    }
}
