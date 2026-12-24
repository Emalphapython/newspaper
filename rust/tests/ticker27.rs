use emalpha_newspaper::parse;

#[test]
fn recover_visible_preview_before_visitor_prompt() {
    let title = "A new project to improve public transit across the city";
    let lead="The transport authority has announced plans to bring new trains to the city by next summer.";
    let prompt =
        "You must log in or register for an account if you want to read the rest of this article.";
    let html=format!("<meta property='og:title' content='{title}'><meta property='og:description' content='{lead}…'><article><h1>{title}</h1><div class='article-body'><div class='article-body__text'><p>{lead}</p></div></div><div class='visitor'><div class='visitor__txt'><p>{prompt}</p></div></div></article>");
    assert_eq!(parse(&html, "en").text, lead);
    for flag in ["hidden", "inert", "data-paid='true'", "class='ad'"] {
        assert!(parse(&html.replace("<p>", &format!("<p {flag}>")), "en")
            .text
            .is_empty());
    }
}

#[test]
fn public_standfirst_beats_unrelated_recommended_card() {
    let title = "A supplier reports quarterly earnings in the middle of the year";
    let lead = "The quarterly report shows a large increase in earnings over the previous year.";
    let card =
        "The new development in the city is expected to create many new jobs for the region.";
    let page=format!("<title>{title}</title><meta property='og:description' content='{lead}'><div class='Article-header'><h1>{title}</h1></div><div class='Article-chapo'>{lead}</div><div class='paywall'><p>Secret material.</p></div><div class='Card-body'><p>{card}</p></div>");
    assert_eq!(parse(&page, "en").text, lead);
    for flag in ["hidden", "data-access='premium'", "data-paid='true'"] {
        let hidden = page.replace(
            "class='Article-chapo'",
            &format!("class='Article-chapo' {flag}"),
        );
        assert!(parse(&hidden, "en").text.is_empty());
        let copy = format!("<div class='Article-header'><h1>{title}</h1></div><div class='Article-chapo' {flag}>{lead}</div>");
        let both = page.replace(
            "<div class='Article-header'>",
            &format!("{copy}<div class='Article-header'>"),
        );
        assert_eq!(parse(&both, "en").text, lead);
    }
}

#[test]
fn market_ticker_does_not_replace_visible_report() {
    let title = "The bank has a new program for its customers";
    let lead = "The offer is available to all customers of the bank from the start of the week.";
    let end = "Customers who already have a card will also be able to take advantage of the offer.";
    let ticker = "<li>USD 100.00 buy 96.22 sell 98.11</li>".repeat(16);
    let page=format!("<meta property='og:title' content='{title}'><meta property='og:description' content='{lead}'><ul class='ticker__list'>{ticker}</ul><article><h1>{title}</h1><div class='post-content'><p>{lead}</p><p>{end}</p></div></article>");
    assert_eq!(parse(&page, "en").text, format!("{lead}\n\n{end}"));
}

#[test]
fn market_table_is_not_a_preview_for_a_restricted_report() {
    let title = "Household spending rose in September";
    let table="<table class='data-pasar__table'><tr><td>Inflation rose to three percent in the last month compared to the previous month.</td></tr></table>";
    let page = format!(
        r#"<title>{title}</title><script type="application/ld+json">{{"isAccessibleForFree":false,"hasPart":{{"cssSelector":".paywall"}}}}</script><div class="paywall"><p>The figures for the report are only available to members of the community.</p></div>{table}"#
    );
    assert_eq!(parse(&page, "en").text, "");
}
