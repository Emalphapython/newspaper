use emalpha_newspaper::parse;
#[test]
fn split_article_prose_keeps_short_facts() {
    let fact = "Production rose 32 percent.";
    let text="The committee released its final economic report after the meeting concluded on Tuesday afternoon.";
    let html=format!("<article><div><div class='article-body space-y-4'><div class='prose prose-lg'><p>{text}</p><p>{fact}</p></div><div><p>Other links</p></div><div class='prose prose-lg'><p>{text}</p><p>{text}</p><p>{text}</p></div></div></div></article>");
    let result = parse(&html, "en").text;
    assert!(result.contains(fact), "{result}");
    assert!(!result.contains("Other links"));
}

#[test]
fn sibling_facts_do_not_displace_linked_introduction() {
    let intro = "The report on economic growth was published by the committee this morning.";
    let fact = "Production rose 32 percent.";
    let text = "The committee released its final economic report after the meeting concluded on Tuesday afternoon.";
    let html = format!("<article><div><div class='article-body'><div class='prose'><p>{fact}</p><p>The <a href='/report'>report</a> on economic growth was published by the committee this morning.</p></div><div class='prose'><p>{text}</p><p>{text}</p><p>{text}</p></div></div></div></article>");
    let result = parse(&html, "en").text;
    assert!(result.contains(intro), "{result}");
    assert!(result.contains(fact), "{result}");
}
