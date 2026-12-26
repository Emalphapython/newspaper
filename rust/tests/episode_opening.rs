use emalpha_newspaper::parse;
const LEAD:&str="The central bank lowered the benchmark interest rate for the first time in a year, according to a statement released on Friday.";
const FACT: &str =
    "The change will affect the cost of borrowing for the largest banks in the country.";
#[test]
fn episode_archive_cannot_displace_episode_description() {
    let archive = format!("<p>{FACT}</p>").repeat(8);
    let page=format!("<main><h1>Market podcast</h1><div><p>{LEAD}</p></div><div class='podcast-episodes__list'><article>{archive}</article></div></main>");
    assert_eq!(parse(&page, "en").text, LEAD);
}
#[test]
fn description_identifies_explanation_before_analysis() {
    let facts = format!("<div><p>{FACT}</p></div>").repeat(8);
    let page=format!("<meta property='og:description' content='Rates fall again'><article><section><header><h2>Rates fall again</h2></header><p>{LEAD}</p></section><section><header><h2>Impact</h2></header><div>{facts}</div></section></article>");
    let text = parse(&page, "en").text;
    assert!(text.contains(LEAD), "{text}");
    assert!(text.contains(FACT));
}

#[test]
fn only_plain_summary_chips_before_article_explanation() {
    let summary = r#"<div class="market__stocksSummary"><span class="header__label">影響銘柄</span><span class="header__chips"><span class="header__chip">銀行Ａ</span><span class="header__chip">銀行Ｂ</span></span></div>"#;
    let facts = format!("<div><p>{FACT}</p></div>").repeat(8);
    let page = format!(
        r#"<meta property="og:description" content="Rates fall again"><article>{summary}<section><header><h2>Rates fall again</h2></header><p>{LEAD}</p></section><section><h2>Impact</h2><div>{facts}</div></section></article>"#
    );
    let text = parse(&page, "en").text;
    assert!(
        text.starts_with(&format!("影響銘柄 銀行Ａ 銀行Ｂ\n\n{LEAD}")),
        "{text}"
    );
    for bad in [
        page.replace("銀行Ａ", "<a href='/'>銀行Ａ</a>"),
        page.replace("header__chip\"", "header__chip\" hidden"),
        page.replace(summary, &format!("<aside>{summary}</aside>")),
        page.replace(summary, &format!("<article>{summary}</article>")),
    ] {
        let text = parse(&bad, "en").text;
        assert!(!text.contains("銀行"), "{text}");
        assert!(text.contains(LEAD));
    }
}
