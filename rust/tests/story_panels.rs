use emalpha_newspaper::parse;

#[test]
fn ai_explanation_must_not_outscore_reporting() {
    let html = format!(r#"<main><div class="ai_explain_body">{}</div><div><p>The index gained 591.99 points during the first day of trading after the holiday.</p><p>The market was closed on Thursday and opened for a short session on Friday.</p></div></main>"#, "<p>A generated explanation of the stocks and the market with many more words than the report contains.</p>".repeat(8));
    let body = parse(&html, "en").text;
    assert!(
        body.contains("591.99") && !body.contains("generated"),
        "{body}"
    );
}

#[test]
fn story_header_and_visible_preview_before_subscription() {
    let body = parse(r#"<main><div class="story-header"><h1>Trading partners</h1><div class="excerpt">The author recalls that the announcement of retaliation had infuriated the president.</div></div><div class="content"><p>The first round of the trade war brought swift retaliation from the other side.</p><div class="lock-screen-container"><div class="paywallcont"><h2>To keep reading, subscribe to our newspaper today.</h2><p>Sign up for the best deal on a subscription to our digital newspaper.</p><p>Cancel anytime to get a full refund for the rest of the year.</p></div></div></div></main>"#,"en").text;
    assert!(
        body.contains("author recalls")
            && body.contains("first round")
            && !body.contains("subscribe"),
        "{body}"
    );
}
