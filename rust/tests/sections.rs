use emalpha_newspaper::parse;

#[test]
fn keep_parallel_text_blocks_inside_one_article_body() {
    let start = "The first round of voting opened in the town on Sunday.";
    let end = "The council announced the results of the election on Tuesday.";
    let page = format!("<article><section itemprop='articleBody'><div><div><p>{start}</p></div></div><div><div><p>{end}</p></div></div></section><section><p>Another story that should stay outside the body.</p></section></article>");
    assert_eq!(parse(&page, "en").text, format!("{start}\n\n{end}"));
}

#[test]
fn keep_deep_siblings_and_exclude_other_body_regions() {
    let first = "The voting started in the early hours of the morning.";
    let second = "After a long meeting, the board agreed on a new plan.";
    let wrapper = |s| format!("<div><div><div><div><p>{s}</p></div></div></div></div>");
    let page = format!("<article><p>Separate prose before the report starts today.</p><section itemprop='articleBody'>{}<div itemprop='articleBody'><p>Another report on the city council.</p></div>{}</section><p>Separate prose after the report ends today.</p></article>",wrapper(first),wrapper(second));
    assert_eq!(parse(&page, "en").text, format!("{first}\n\n{second}"));
}
