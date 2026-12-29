use emalpha_newspaper::parse_with_url;

const URL: &str = "https://news.example/ferry-pass";
const TITLE: &str = "Ferry board lowers fares for night workers";
const LEAD: &str =
    "The North Bay ferry board approved a 27% discount for people returning from late shifts.";
const FIRST: &str =
    "The last service leaves the south landing after the factory closes its doors at midnight.";
const SECOND: &str =
    "The operator will put two extra boats into service when the new timetable begins in June.";
const TIME: &str = "<time datetime='2026-05-03'>3 May</time>";

fn page() -> String {
    format!(
        "<title>{TITLE}</title><link rel='canonical' href='{URL}'><main><h1>{TITLE}</h1>{TIME}\
         <div class='standfirst'><p>{LEAD}</p></div>\
         <article><p>{FIRST}</p><p>{SECOND}</p></article></main>"
    )
}

#[test]
fn a_separate_standfirst_carries_the_decision_exactly_once() {
    let page = page();
    for html in [
        page.clone(),
        page.replace(TIME, ""),
        page.replace("<article>", &format!("<article><p>{LEAD}</p>")),
    ] {
        assert_eq!(
            parse_with_url(&html, URL, "en").text,
            [LEAD, FIRST, SECOND].join("\n\n")
        );
    }
}

#[test]
fn the_visible_header_lead_must_agree_with_its_description() {
    let title = "市営住宅の家賃を引き下げへ";
    let lead =
        "若葉市の住宅局は、建物の改修工事が続く市営住宅で来月から家賃を24％引き下げると発表した。";
    let first = "入居者からは日中の騒音がひどく、窓も開けられないという声が相次いでいた。";
    let second = "担当者は、民間企業が管理している社宅については対象から外すと説明した。";
    let visible = lead.replace("24％", "<strong>24％</strong>");
    let html = format!(
        "<title>{title}</title><meta property='og:description' content='{lead}'>\
         <main><header><h1>{title}</h1><div class='intro'>{visible}</div></header>\
         <article><p>{first}</p><p>{second}</p></article></main>"
    );
    assert_eq!(
        parse_with_url(&html, URL, "ja").text,
        [lead, first, second].join("\n\n")
    );
    for disputed in [
        html.replacen("24％", "12％", 1),
        html.replace("<strong>", "<strong data-private='true'>"),
        html.replace("<main>", "<main><article><p>別件。</p></article>"),
        html.replace(
            "<main>",
            "<meta property='og:description' content='別件'><main>",
        ),
    ] {
        assert_eq!(
            parse_with_url(&disputed, URL, "ja").text,
            [first, second].join("\n\n")
        );
    }
}

#[test]
fn a_publisher_suffix_preserves_the_visible_headline() {
    for (page_title, social_title) in [
        (format!("{TITLE} | Bay Desk"), TITLE.to_owned()),
        (TITLE.to_owned(), format!("{TITLE} - Bay Desk")),
    ] {
        let html = page().replace(
            &format!("<title>{TITLE}</title>"),
            &format!(
                "<title>{page_title}</title><meta property='og:title' content='{social_title}'>\
                 <meta property='og:site_name' content='Bay Desk'>"
            ),
        );
        assert_eq!(
            parse_with_url(&html, URL, "en").text,
            [LEAD, FIRST, SECOND].join("\n\n")
        );
    }
}

#[test]
fn a_visible_intro_under_the_matching_headline_stops_at_the_article() {
    let title = "Harper Rail lowers fares for night workers";
    let lead = "Harper Rail confirmed a 27% discount on all fares after midnight for the next three months.";
    let other =
        "Other construction firms suggested higher prices for shipping from an inland warehouse.";
    let aside =
        format!("<aside><h3>Other news</h3><a href='/more'>Trade</a><p>{other}</p></aside>");
    let html = format!(
        "<title>{title} | City Desk</title><main><div class='headline'><h1>{title}</h1>\
         <div class='intro'>{lead}</div></div>\
         <article><p>{FIRST}</p><p>{SECOND}</p></article>{aside}</main>"
    );
    for page in [html.clone(), html.replace(&aside, "")] {
        assert_eq!(
            parse_with_url(&page, URL, "en").text,
            [lead, FIRST, SECOND].join("\n\n")
        );
    }
    for disputed in [
        html.replacen(lead, other, 1),
        html.replace("<title>", "<title>Different "),
        html.replace("class='intro'", "class='intro' data-story-id='7'"),
        html.replace("<article>", "<article><h2>Other news</h2>"),
        html.replace("<aside>", "<article>")
            .replace("</aside>", "</article>"),
    ] {
        let body = parse_with_url(&disputed, URL, "en").text;
        assert!(
            body.contains(FIRST) && !body.contains(lead) && !body.contains(other),
            "{body}"
        );
    }
}

#[test]
fn an_adjacent_article_does_not_authorize_an_unrelated_or_restricted_lead() {
    let html = page();
    for disputed in [
        html.replace("standfirst", "box"),
        html.replace("<div ", "<div hidden "),
        html.replace("<div ", "<div data-ad-slot='top' "),
        html.replace("<div ", "<div itemprop='comment' "),
        html.replace("<div ", "<div data-story-url='/another' "),
        html.replacen("<p>", "<p data-status='draft'>", 1),
        html.replace("<title>", "<title>Earlier "),
        html.replace(URL, "https://news.example/other"),
        html.replace(
            "<main>",
            "<meta property='og:description' content='Other news'><main>",
        ),
        html.replace("<article>", "<article><h2>Other news</h2>"),
        html.replace("<article>", "Other news<article>"),
        html.replace("<article><p>", "<article><p data-story-url='/other'>"),
        html.replace("<article><p>", "<article><p itemprop='comment'>"),
        html.replace(
            "<main>",
            "<meta property='og:title' content='Other news'><main>",
        ),
        html.replace(
            "<main>",
            "<meta name='og:title' content='Other news'><main>",
        ),
        html.replace(
            "<main>",
            "<meta name='og:description' content='Other news'><main>",
        ),
    ] {
        let body = parse_with_url(&disputed, URL, "en").text;
        assert!(!body.contains(LEAD) && body.contains(SECOND), "{disputed}");
    }
}
