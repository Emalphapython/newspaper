use emalpha_newspaper::parse;
#[test]
fn retains_the_visible_summary_before_a_trt_body() {
    let lead = "The central banks agreed to raise rates by between 25 and 50 basis points.";
    let first = "The board voted on Monday to approve the policy at a meeting in the capital.";
    let second = "The finance minister said this would help keep prices stable over the next year.";
    let page=format!("<meta property='og:description' content='{lead}'>\
<main><section><div><div class='font-body font-light'>{lead}</div></div></section>\
<section><div id='TRT-ARTICLE-BODY-ID'><div><p>{first}</p><p>{second}</p></div></div></section></main>");
    assert_eq!(
        parse(&page, "en").text,
        format!("{lead}\n\n{first}\n\n{second}")
    );
    assert_eq!(
        parse(&page.replace("og:description", "other"), "en").text,
        format!("{first}\n\n{second}")
    );
}
