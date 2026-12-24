use emalpha_newspaper::parse;
const A: &str =
    "The members of the monetary committee voted unanimously to raise the interest rate this week.";
#[test]
fn keep_labeled_metrics_inside_selected_story() {
    let html=format!("<article><div><p>{A}</p><section><h3>Committee voting figures for the latest board meeting on Wednesday</h3><div><div class=grid><div><div>Reserve rate</div><div class=tabular-nums>4.15%</div></div><div><div>Votes</div><div class=tabular-nums>12 of 12</div></div><div hidden><div>Secret</div><div class=tabular-nums>77</div></div></div></div><p>These figures are from the bank's report released on Wednesday.</p></section><p>{A}</p></div></article>");
    let v = parse(&html, "en").text;
    assert!(
        v.contains("Reserve rate")
            && v.contains("4.15%")
            && v.contains("12 of 12")
            && !v.contains("Secret"),
        "{v}"
    );
}
#[test]
fn static_quote_instead_of_embed_consent() {
    let quote = "Bank stocks fall to the most oversold level since March 2023";
    let html=format!("<article><div class=article-body><div data-embed='twitter'><p>By loading this content you agree to third-party cookies and tracking.</p><template><blockquote class=twitter-tweet><p>{quote}</p>— Source <a href='https://x.com/source/status/123?x'>Tuesday</a></blockquote></template></div><p><a href='https://x.com/source/status/123/photo/1'>https://x.com/source/status/123/photo/1</a></p><p>{A}</p><p>{A}</p></div></article>");
    let v = parse(&html, "en").text;
    assert!(v.contains(quote) && !v.contains("cookies"), "{v}");
    assert!(!parse(&html.replace("123/photo", "456/photo"), "en")
        .text
        .contains(quote));
}
