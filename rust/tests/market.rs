use emalpha_newspaper::parse;
const A:&str="The firm operates an international engineering business and supplies equipment to customers in Europe and Asia.";
const B: &str =
    "An unrelated story about the war and the government was also in the headlines this week.";
#[test]
fn market_description_over_quotes() {
    let stats=format!("<div class='overviewStats'><ul>{}</ul></div>", "<li>Previous Close 41.44</li><li>Open Price 41.34</li><li>Bid 42.35 x --</li><li>Market Cap 100.34B</li>".repeat(18));
    let profile=format!("<section id='main-content-wrapper'>{stats}<div><div><div><p id='company-overview-description-ABC'>{A}</p></div></div></div></section>");
    assert_eq!(parse(&profile, "en").text, A);
    assert!(parse(&profile.replace("<p ", "<p hidden "), "en")
        .text
        .contains("Previous Close"));
    assert!(!parse(&stats, "en").text.is_empty());
}
#[test]
fn recommendations_are_not_the_article() {
    let html = format!(
        "<article><p>{A}</p></article><div id='recommended-article-stream'>{}</div>",
        format!("<p>{B}</p>").repeat(6)
    );
    assert_eq!(parse(&html, "en").text, A);
}
