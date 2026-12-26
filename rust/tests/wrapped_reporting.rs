use emalpha_newspaper::parse;
const A:&str="省分公司召开专题会议，各地分支机构通过视频参加了讨论。与会代表介绍了今年以来的主要工作和明年的计划，并提出了新的业务协同目标。";
fn sample() -> String {
    format!("<div class='content Sidebar'><div><h1>全省工作会议</h1><div>{}<p>免责声明：这里是转载声明。</p></div></div></div>",(1..=6).map(|i|format!("<p>{i}月，{A}</p>")).collect::<String>())
}
#[test]
fn main_column_inside_layout_with_sidebar() {
    let html = sample();
    let text = parse(&html, "zh").text;
    assert!(
        text.contains("1月") && text.contains("6月") && !text.contains("免责声明"),
        "{text}"
    );
    for x in [
        html.replace("content Sidebar", "Sidebar"),
        html.replace("<div>", "<div hidden>"),
        html.replace("<div>", "<div data-access='premium'>"),
        html.replace("<h1>", "<h1>Other</h1><h1>"),
    ] {
        assert!(parse(&x, "zh").text.is_empty());
    }
}
#[test]
fn sharing_shell_around_declared_body() {
    let p="정부가 23일 174개 기관의 지방 이전을 추진하는 계획을 발표했다. 가장 이목이 집중된 한국은행은 세종으로 가게 됐다.";
    let html=format!("<article><div itemprop='articleBody'><div class='entry-content'><div id='theme_social_sharing'><div id='theme_contents'><p>{p}</p><p>{p}</p><p>{p}</p></div><div class='share'>Unwanted</div></div></div></div></article>");
    let t = parse(&html, "ko").text;
    assert!(t.contains("174") && !t.contains("Unwanted"), "{t}");
}
#[test]
fn completed_story_in_nested_layout_table() {
    let p="กนง.มีมติเอกฉันท์คงอัตราดอกเบี้ยนโยบายที่ 1% พร้อมคาดเศรษฐกิจไทยปี 69 โต 2.5% ปี 70 ขยายตัว 2.4% ก่อนเร่งเป็น 2.6% ในปี 71";
    let html = format!(
        r#"<main><!--$?--><template id="B:0"></template></main><div hidden id="S:0"><article><h1>รายงาน</h1><article data-t-area="article_body"><table><tr><td><table><tr><td>{}</td></tr></table></td></tr></table></article></article></div><script>$RC("B:0","S:0")</script><dialog data-paywall id="paywall-title">Unrelated</dialog>"#,
        format!("<p>{p}</p>").repeat(5)
    );
    assert!(parse(&html, "th").text.contains("2.5%"));
    for h in [
        html.replace("$RC", "ignored"),
        html.replace("data-t-area", "data-access='paid' data-t-area"),
        html.replace("<td>", "<td hidden>"),
    ] {
        assert!(parse(&h, "th").text.is_empty());
    }
}

#[test]
fn completed_public_page_behind_loading_shell() {
    let p="The Bank voted to keep interest rates unchanged and revised its projection for growth in the coming year.";
    let html = format!(
        r#"<platform-shell app-id="news" style="visibility:hidden"><div data-platform-shell-fallback aria-hidden="true"></div><div data-platform-shell-page><main><!--$?--><template id="B:0"></template></main></div></platform-shell><div hidden id="S:0"><article><h1>Interest rates</h1><article data-t-area="article_body"><table><tr><td><table><tr><td>{}</td></tr></table></td></tr></table></article></article></div><script>$RC("B:0","S:0")</script><dialog data-paywall id="paywall-title">Unrelated</dialog>"#,
        format!("<p>{p}</p>").repeat(5)
    );
    assert!(parse(&html, "en").text.contains("revised"));
    for h in [
        html.replace("visibility:hidden", "display:none"),
        html.replace("$RC", "unknown"),
        html.replace("app-id", "data-access='paid' app-id"),
        html.replace(
            "data-platform-shell-page",
            "hidden data-platform-shell-page",
        ),
    ] {
        assert!(parse(&h, "en").text.is_empty());
    }
}
