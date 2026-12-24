use emalpha_newspaper::parse;
const START: &str =
    "The budget was introduced in parliament on Tuesday after several months of negotiations.";
const END: &str =
    "The government will submit the final report to parliament before the end of the month.";
fn check(panel: &str, fact: &str) {
    let page=format!("<main><div data-testid='text-module'><div><p>{START}</p></div><div><p>{END}</p></div><div><p>{START} Another statement.</p></div>{panel}<div><p>{END} Another sentence.</p></div><div><p>{START}</p></div></div></main>");
    if panel.contains("aria-expanded") {
        assert!(!parse(
            &page.replace("aria-expanded='true'", "aria-expanded='false'"),
            "en"
        )
        .text
        .contains(fact));
    }
    let text = parse(&page, "en").text;
    assert_eq!(text.matches(fact).count(), 1, "{text}");
    assert!(!parse(
        &page.replace(panel, &format!("<div hidden>{panel}</div>")),
        "en"
    )
    .text
    .contains(fact));
}
#[test]
fn inline_timeline() {
    check("<aside title='Career' data-print='inline-media'><h2>Career:</h2><ul><li>Consultant (2014 — 2016)</li><li>Federal advisor (2016 — 2017)</li><li>Representative (since 2022)</li></ul></aside>","Federal advisor (2016");
}
#[test]
fn embedded_quotation() {
    check("<p></p><div data-embed-button='paragraphs'><div><div><blockquote><cite>After the review, we could save nearly 300 million in spending.</cite><footer>Minister for finance</footer></blockquote></div></div></div>","nearly 300 million");
}
#[test]
fn expanded_glossary() {
    check("<div><h2><button aria-expanded='true' aria-controls='term'>What is the interest rate?</button></h2><div id='term'><div data-testid='text-module'><div><p>The policy rate is the interest rate at which the central bank lends money to commercial banks.<br><br>Restrictive monetary policy may lower inflation.</p></div></div></div></div>","Restrictive monetary policy");
}
#[test]
fn emphasis_does_not_fragment_glossary() {
    check("<div><h2><button aria-expanded='true' aria-controls='term'>What is the interest rate?</button></h2><div id='term'><div data-testid='text-module'><div><p>The policy rate is the interest rate at which the central bank lends money to commercial banks.<br><br>Restrictive monetary policy may <strong>lower</strong> inflation.</p></div></div></div></div>","Restrictive monetary policy may lower inflation.");
}
