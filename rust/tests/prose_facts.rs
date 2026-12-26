use emalpha_newspaper::parse;
const P:&str="The central bank announced new rates for the coming year after considering the economy and growth in employment.";
fn middle(detail: &str) -> String {
    parse(&format!("<article><div class=entry-content><p>{P}</p><p>{P}</p>{detail}<p>{P}</p><p>{P}</p></div></article>"),"en").text
}
#[test]
fn chart_labels_in_figure() {
    let v=middle("<figure><p>Annual totals</p><div><div>Latvia — <strong>8</strong></div></div><div><div>Croatia — <strong>7</strong></div></div></figure>");
    assert!(v.contains("Latvia — 8") && v.contains("Croatia — 7"), "{v}");
}
#[test]
fn linked_labels_in_table() {
    let v=middle("<table><tr><td><p><a href='/x'>City Bank</a></p><p>Reserve</p></td><td>7%</td><td>Minimum deposit for this account is one thousand euros.</td></tr></table>");
    assert!(v.contains("City Bank"), "{v}");
}
#[test]
fn table_note() {
    let v=middle("<div><div><span>單位：股（不含外資自營商）</span></div><div><table><tr><td>7%</td></tr></table></div></div>");
    assert!(v.contains("不含外資自營商"), "{v}");
}
#[test]
fn compact_tail() {
    let v=parse(&format!("<article><section><p class=story>{P}</p><p class=story>策略</p><p class=story>中性</p><p class=story>风险</p><p class=story>政策变化</p><p class=more>分享</p></section></article>"),"zh").text;
    assert!(v.contains("政策变化") && !v.contains("分享"), "{v}");
}
#[test]
fn editorial_fact_box() {
    let v=middle("<div><div class='toolBox redakce'><h2>Facts</h2><div><p>69% of the survey respondents were still active in the workforce at the time of the study.</p></div></div></div>");
    assert!(v.contains("69%"), "{v}");
}
