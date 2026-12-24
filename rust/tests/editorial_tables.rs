use emalpha_newspaper::parse;
const LEAD: &str =
    "The markets moved higher as traders considered the cost of the new settlement agreement.";
const END: &str =
    "The recent gains were stronger than analysts had predicted for the close of the year.";
#[test]
fn visible_table_caption_precedes_values() {
    let html=format!("<div class='article-body'><p>{LEAD}</p><div><table><caption class='caption-bottom'>Annual returns through October 31, 2026</caption><tr><td>One year</td><td>Two years</td></tr><tr><td>4.73%</td><td>2.15%</td></tr></table></div><p>{END}</p></div>");
    let b = parse(&html, "en").text;
    assert!(b.contains("Annual returns through October 31, 2026"), "{b}");
    assert!(b.find("Annual returns").unwrap() < b.find("4.73%").unwrap());
    assert!(!parse(
        &html.replace("<caption class='caption-bottom'>", "<caption hidden>"),
        "en"
    )
    .text
    .contains("October"));
}
#[test]
fn settlement_table_after_prose() {
    let html=format!("<div class='ck-editor article'><p>{LEAD} {END}</p><table><tr><td colspan='2'><p>Settlement prices:</p></td></tr><tr><td><p>Gold</p></td><td><p>3801.80</p></td></tr><tr><td><p>Silver</p></td><td><p>45.467</p></td></tr></table><div><strong class='ckeCaption'>* Closing prices on 09 December 2026.</strong></div></div>");
    let b = parse(&html, "en").text;
    assert!(
        b.contains("3801.80") && b.contains("45.467") && b.contains("09 December"),
        "{b}"
    );
    assert!(!parse(&html.replace("<table>", "<table hidden>"), "en")
        .text
        .contains("3801.80"));
}
#[test]
fn css_bar_rows_between_legend_and_source() {
    let row = |date: &str, price: &str| {
        format!("<div><div><span>{date}</span><strong>{price}</strong></div><div style='width:78%;height:20px;'></div></div>")
    };
    let html=format!("<div class='article-content'><p>{LEAD}</p><div><p>CDS de cinco anos, em pontos-base</p>{}{}<p>Source: local stock exchange statistics.</p></div><p>{END}</p></div>",row("03/12","136,67"),row("04/12","140,18"));
    let b = parse(&html, "en").text;
    assert!(
        b.contains("03/12 136,67") && b.contains("04/12 140,18"),
        "{b}"
    );
    assert!(!parse(&html.replace("<strong>", "<strong hidden>"), "en")
        .text
        .contains("136,67"));
}
