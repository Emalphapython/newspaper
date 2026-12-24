use emalpha_newspaper::parse;
#[test]
fn matching_sections_after_chart() {
    let first = "两家银行今日发布年度报告，公司实施现金分红的方案，每股派发现金红利0.119元。";
    let second = "第二家银行公告称，公司实施半年度分红派息，每股派发现金红利0.168元。";
    let html = format!("<div id='article-content'><div class='rich_media_content'><section><section style='color:blue'><p>{first}</p><p>{first}</p></section><section><img src='chart'></section><section style='color:blue'><p>{second}</p></section><section hidden style='color:blue'><p>不相关的银行每股派发现金红利0.999元，结果将于明年公布。</p></section></section></div></div>");
    let text = parse(&html, "zh").text;
    assert!(
        text.contains(first) && text.contains(second) && !text.contains("0.999"),
        "{text}"
    );
}
