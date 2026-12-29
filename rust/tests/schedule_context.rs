use emalpha_newspaper::parse_with_url;

const URL: &str = "https://news.example/markets/this-week";
const INTRO: &str =
    "The council will review the export figures on Tuesday after a request from the union.";
const DETAIL: &str =
    "Factories shipped 36,000 units this month. Officials will present the final count on Friday.";
const NEWS: &str = "Domestic stock exchanges close for their annual meeting";

fn page(summary: &str, first: &str, second: &str, boundary: &str) -> String {
    let rows = (0..10).map(|n| format!(
        "<li><time>{n:02}:00</time><div><p>{NEWS} {n}</p><p>New information due at noon</p></div></li>"
    )).collect::<String>();
    format!(
        "<title>Economic releases and the export outlook</title>\
         <meta property='og:type' content='article'>\
         <meta property='og:title' content='Economic releases and the export outlook'>\
         <meta property='og:description' content='{summary}'>\
         <main><article><h1>Trade outlook and weekly schedule</h1>\
         <div><p>{first}</p><p>{second}</p>{boundary}\
         <section><div><div><h3>Monday</h3><ul>{rows}</ul></div></div></section>\
         </div></article></main>"
    )
}

#[test]
fn calendar_does_not_replace_the_report_that_explains_it() {
    let first = INTRO.replace("export figures", "<a href='/data'>export figures</a>");
    let first = format!("{first} Prices were up 4.7%.");
    let html = page(INTRO, &first, DETAIL, "");
    let text = parse_with_url(&html, URL, "en").text;
    assert!(
        text.starts_with(&format!("{INTRO} Prices were up 4.7%.\n\n{DETAIL}")),
        "{text}"
    );
    assert_eq!(text.matches("36,000").count(), 1);
    assert!(text.contains(NEWS), "{text}");
}

#[test]
fn an_unspaced_report_can_precede_a_nested_schedule() {
    let lead = "이번 주 물가 전망을 발표할 경제위원회는 경기 위축으로 기준금리를 연 3.25%로 인하한다고 발표했다.";
    let detail = "한국 무역협회는 1월 2일에 수출 실적을 발표한다. 지난달 반도체 수출은 67.4% 늘었지만 전체 수출과 수입 통계는 아직 발표되지 않았다.";
    let html = page(lead, lead, detail, "")
        .replace("<main>", &format!("<meta property='og:url' content='{URL}/'><link rel='canonical' href='{URL}/'><main>"))
        .replace(
            "Economic releases and the export outlook",
            "주간 경제 전망과 수출 통계 발표",
        )
        .replace("Trade outlook and weekly schedule", "주간 수출과 물가 전망")
        .replace(
            NEWS,
            "한국과 독일의 금융 시장이 봄을 맞아 전국적으로 휴장한다",
        )
        .replace("New information due at noon", "내일 정오에 최신 통계 공개");
    let text = parse_with_url(&html, URL, "ko").text;
    assert!(text.starts_with(&format!("{lead}\n\n{detail}")), "{text}");
}

#[test]
fn a_schedule_cannot_pull_in_a_separate_or_hidden_report() {
    let page = page(INTRO, INTRO, DETAIL, "");
    for (case, html) in [
        page.replace("<div><p>The", "<div><p hidden>The"),
        page.replace(
            "<main>",
            "<meta property='og:url' content='https://news.example/markets/last-week'><main>",
        ),
        page.replace("<main>", "<link rel='canonical' href='?unrelated'><main>"),
        page.replace("<div><p>The", "<div><p data-story-url='/other'>The"),
        page.replace("<section>", "</div></article><article><div><section>"),
        page.replace("<section>", "<h2>Other report</h2><section>"),
        page.replacen(INTRO, "Other news about international markets.", 1),
        page.replace("<p>Factories", "<p data-access='private'>Factories"),
        page.replacen(INTRO, INTRO.trim_end_matches("the union."), 1),
        page.replace(
            "<p>Factories",
            "<p><span data-requires-subscription='true'>Factories</span>",
        ),
        page.replace("<p>Factories", "<p role='complementary'>Factories"),
        page.replace("<section>", "<section data-story-url='/another-story'>"),
        page.replace(
            "<article>",
            "<article data-author='committee' data-story-url='/another-story'>",
        ),
        page.replace("<section>", "<section itemprop='comment'>"),
        page.replace(
            "<main>",
            "<meta property='og:description' content='Unrelated forecasts'><main>",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let text = parse_with_url(&html, URL, "en").text;
        assert!(
            !text.contains(INTRO) && !text.contains(DETAIL),
            "case {case}: {text}"
        );
        assert!(text.contains(NEWS));
    }
}

#[test]
fn conflicting_parent_and_calendar_ownership_must_not_join_stories() {
    let html = page(INTRO, INTRO, DETAIL, "");
    for altered in [
        html.replace("<main>", "<main data-story-url='/another'>"),
        html.replace("<main>", "<main data-publication-status='draft'>"),
        html.replace("<ul>", "<ul data-story-url='/another'>"),
        html.replace(
            "<main>",
            "<meta name='og:url' content='https://news.example/another'><main>",
        ),
    ] {
        let text = parse_with_url(&altered, URL, "en").text;
        assert!(!text.contains(DETAIL) || !text.contains(NEWS), "{text}");
    }
}
