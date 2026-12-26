use emalpha_newspaper::parse;
const BODY:&str="<p>– said the chair of the committee during a meeting on the future of public services across the country.</p><p>The board has decided to extend the review of the agreement for another three months to give members time to respond.</p>";
#[test]
fn quotation_preceding_an_attribution() {
    let quote = "„A cenzúra terén találkozott egymással ez a két rendszer”";
    let page = format!(
        "<body><div><blockquote><p>{quote}</p></blockquote>{BODY}{BODY}{BODY}</div></body>"
    );
    assert!(parse(&page, "en").text.starts_with(quote));
    assert!(!parse(&page.replace("– said", "We asked"), "en")
        .text
        .contains(quote));
}
#[test]
fn description_cut_short_in_metadata() {
    let lead="The members of the committee agreed that they would try to reach a consensus before holding a vote.";
    let page=format!("<meta property='og:description' content='{}'><main><div><h1>Committee meeting today</h1></div><div class='description'><p>{lead}</p></div><div><div><div>{BODY}{BODY}</div></div></div></main>",&lead[..80]);
    assert!(parse(&page, "en").text.starts_with(lead));
    assert!(
        !parse(&page.replacen("The members", "Different members", 1), "en")
            .text
            .contains(lead)
    );
}
