use emalpha_newspaper::parse;

#[test]
fn corroborated_headline_preserves_separator_between_spans() {
    let page = "<title>City vote: Will the plan pass? - Daily</title><meta property='og:title' content='City vote: Will the plan pass?'><h1><span>City vote</span> <span aria-hidden='true'> - </span> <span>Will the plan pass?</span></h1>";
    assert_eq!(parse(page, "en").title, "City vote: Will the plan pass?");
    assert!(!parse(
        &page.replace("content='City vote:", "content='Court vote:"),
        "en"
    )
    .title
    .starts_with("Court"));
}

#[test]
fn social_and_visible_heading_agree_on_colon_spacing() {
    let page = "<title>City vote:Will the plan pass? - Daily</title><meta property='og:title' content='City vote: Will the plan&nbsp;pass?'><h1>City vote: Will the plan&nbsp;pass?</h1>";
    assert_eq!(
        parse(page, "en").title,
        "City vote: Will the plan\u{a0}pass?"
    );
}

#[test]
fn a_correctly_spaced_title_does_not_inherit_social_line_breaks() {
    let page = "<title>City vote: Will the plan pass? - Daily</title><meta property='og:title' content='City vote: \nWill the plan pass?'><h1>City vote: Will the plan pass?</h1>";
    assert_eq!(parse(page, "en").title, "City vote: Will the plan pass?");
}
