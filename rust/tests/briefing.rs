use emalpha_newspaper::parse;

#[test]
fn keep_grouped_briefing_links_only_in_the_report() {
    let lead = "The morning briefing covers shares and investments following the recent changes in market conditions.";
    let mut html = format!("<article><div itemprop='articleBody'><p>{lead}</p><p>The minister reported that trade increased during the year in several key markets.</p>");
    for h in ["DOMESTIC SHARES", "GLOBAL MARKETS"] {
        html.push_str(&format!("<p class='pSubTitle'>{h}</p>"));
        for i in 1..=3 {
            html.push_str(&format!("<p class='pBody'>* <a href='/market/{i}'>{h} Company {i} forecasts 37.5% growth in the coming year</a></p>"));
        }
    }
    html.push_str("</div></article>");
    let text = parse(&html, "en").text;
    assert_eq!(text.matches("37.5%").count(), 6, "{text}");
    assert!(text.contains("DOMESTIC SHARES\n\n* DOMESTIC SHARES Company 1"));
    for other in [
        html.replace("href=", "class='sponsored' href="),
        html.replace("articleBody", "related"),
        html.replace("class='pBody'", "hidden class='pBody'"),
        html.replace("href=", "rel='sponsored' href="),
    ] {
        assert!(!parse(&other, "en").text.contains("37.5%"));
    }
}
