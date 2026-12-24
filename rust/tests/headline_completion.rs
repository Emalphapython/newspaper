use emalpha_newspaper::parse;

#[test]
fn restore_truncated_word_from_matching_visible_and_social_headline() {
    let full =
        "تخفيض الضرائب على الخمور يفجر سجالا داخل البرلمان المغربي حول الاعتبارات الصحية والاجتماعية";
    let page = format!("<title>تخفيض الضرائب على الخمور يفجر سجالا داخل البرلمان المغربي حول الاعتبارات الصحية والا...</title><meta property='og:title' content='{}'><h1>{full}</h1>",full.replace("حول ", "حول  "));
    assert_eq!(parse(&page, "ar").title, full);
    assert!(parse(&page.replace("<h1>", "<h1 hidden>"), "ar")
        .title
        .ends_with("..."));
}

#[test]
fn separate_series_label_is_not_part_of_article_heading() {
    let h = "흔들리는 반도체, 비반도체가 코스피 구원투수 될까요";
    let page = format!("<title>[경제뭔데]{h} - 신문</title><meta property='og:title' content='[경제뭔데]{h}'><h1>{h}</h1>");
    assert_eq!(parse(&page, "ko").title, h);
    assert_eq!(
        parse(&page.replace("<h1>", "<h1>[경제뭔데]"), "ko").title,
        format!("[경제뭔데]{h}")
    );
}

#[test]
fn preserve_intentional_pause_after_a_complete_word() {
    let page = "<title>Next week in markets…</title><meta property='og:title' content='Next week in markets  and the global economy'><h1>Next week in markets and the global economy</h1>";
    assert_eq!(parse(page, "en").title, "Next week in markets…");
}
