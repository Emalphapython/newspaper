use emalpha_newspaper::parse;

const BODY: &str = "The government is preparing to sell its first bonds by the end of this financial year in March. The cost of running the programme will rise according to the new budget.";
#[test]
fn dateline_before_preview() {
    let lead = "सिटी रिपोर्टर |समस्तीपुर";
    let html = format!("<main><p>{lead}</p><div class='paywallBlockedContent'><div>.</div><p>{BODY}</p></div></main>");
    assert_eq!(parse(&html, "en").text, format!("{lead}\n\n{BODY}"));
    let other = html.replace("|", "-");
    assert!(!parse(&other, "en").text.contains(lead));
}

#[test]
fn subtitle_after_headline() {
    let lead = "Can the market support the rising price of a new apartment?";
    let html = format!("<main><div><h1>Housing prices</h1><div class='article-header__subttl'>{lead}</div></div><div><p>{BODY}</p></div></main>");
    assert_eq!(parse(&html, "en").text, format!("{lead}\n\n{BODY}"));
    let other = html.replace("h1", "strong");
    assert!(!parse(&other, "en").text.contains(lead));
}

#[test]
fn titled_update() {
    let lead = "Workers demand higher pay and more staff";
    let html = format!("<main><div class='cell-title'><h2>{lead}</h2></div><div class='cell-description'><p>{BODY}</p></div></main>");
    assert_eq!(parse(&html, "en").text, format!("{lead}\n\n{BODY}"));
    let other = html.replace("cell-description", "other");
    assert!(!parse(&other, "en").text.contains(lead));
}

#[test]
fn headline_on_truncated_login_preview() {
    let lead = "Government to issue £1.5bn in bonds";
    let html = format!("<meta property='og:type' content='article'><article><div class='title'><h1>{lead}</h1></div><section class='content'>{BODY} More...<form><input type=password></form></section></article>");
    assert_eq!(parse(&html, "en").text, format!("{lead}\n\n{BODY} More..."));
    let other = html.replace("password", "text");
    assert!(!parse(&other, "en").text.contains(lead));
}
