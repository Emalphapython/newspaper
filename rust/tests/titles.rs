use emalpha_newspaper::parse;

#[test]
fn og_nonbreaking_space_does_not_create_a_false_heading_match() {
    // Reduced from uproxx.com2.html. The fork normalizes h1 but only trims meta content.
    let page = r#"<title>A touring show</title>
        <meta property="og:title" content="A touring stage&nbsp;show">
        <h1>A touring stage&nbsp;show</h1>"#;
    assert_eq!(parse(page, "en").title, "A touring show");
    assert_eq!(
        parse(&page.replace("&nbsp;", " "), "en").title,
        "A touring stage show"
    );
}

#[test]
fn first_og_property_wins_and_empty_property_uses_first_name() {
    let page = r#"<title>City budget update | News</title>
        <meta property="og:title" content="City budget">
        <meta property="og:title" content="City">
        <meta name="og:title" content="City budget update">
        <meta name="og:title" content="City">"#;
    assert_eq!(parse(page, "en").title, "City budget");
    assert_eq!(
        parse(
            &page.replace("content=\"City budget\"", "content=\"\""),
            "en"
        )
        .title,
        "City budget update"
    );
}

#[test]
fn split_headline_confirmed_by_all_three_fields() {
    let story = "Green finance between Britain - Vietnam: unlocking capital for a clean economy";
    let page = format!("<title>{story}</title><meta property='og:title' content='{story}'><h1 style='display:none'>{story}</h1>");
    assert_eq!(parse(&page, "en").title, story);
    assert_eq!(
        parse(
            &page.replace(
                &format!(">{story}</h1>"),
                ">Different title for the report</h1>"
            ),
            "en"
        )
        .title,
        "Vietnam: unlocking capital for a clean economy"
    );
}
#[test]
fn preserve_matching_quoted_interview_headline_in_article_header() {
    let story = "«Plan in progress». When construction can start — a city planner explains";
    let page=format!("<title>New construction - A plan is ready / Local</title><meta property='og:title' content='{story}'><article><header><h1>{story}</h1></header></article>");
    assert_eq!(parse(&page, "en").title, story);
    assert!(!parse(&page.replace("<h1>", "<h1 hidden>"), "en")
        .title
        .contains("construction can start"));
}

#[test]
fn double_escaped_ampersand_does_not_split_a_ratio() {
    let story = "L&T Pros and Cons: P/E of 27.26 Against Industry 22.89";
    let encoded = story.replace('&', "&amp;amp;");
    let html = format!(
        "<title>{encoded}</title><meta property='og:title' content='{encoded}'><h1>{story}</h1>"
    );
    assert_eq!(parse(&html, "en").title, story);
    let unrelated = html.replace("L&T Pros", "Different company and different pros");
    assert!(!parse(&unrelated, "en")
        .title
        .starts_with("Different company"));
}

#[test]
fn numeric_slashes_belong_to_the_headline() {
    for (raw, expected) in [
        (
            "Council votes on the budget for 2027/2028",
            "Council votes on the budget for 2027/2028",
        ),
        (
            "Quarterly budget review 2027/28 / News",
            "Quarterly budget review 2027/28",
        ),
        (
            "New regulations take effect 12/31/2027",
            "New regulations take effect 12/31/2027",
        ),
        (
            "Council votes on the budget / Local",
            "Council votes on the budget",
        ),
    ] {
        assert_eq!(
            parse(&format!("<title>{raw}</title>"), "en").title,
            expected
        );
    }
}
