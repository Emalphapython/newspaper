use emalpha_newspaper::parse;
const A:&str="The city council has voted to expand the network in the northern region with funding from the national government.";
const B: &str =
    "The city expects to complete the construction of the network within the next five years.";
const C: &str =
    "The official rate can differ from the amount the banks actually pay for the currency.";
#[test]
fn numbered_release() {
    let section = |v: &str| {
        format!("<section class='l-sec'><div class='l-sec__inner--w900'>{v}</div></section>")
    };
    let html=format!("<main class='re-news l-main'>{}{}{}<aside>Suggested stories</aside></main>",section(&format!("<h1>Expansion of the network<br><span class='sub-title'>Service begins on March 15</span></h1><p class='news-date'>April 2026</p><p>{A}</p>")),section(&format!("<h2>1. Service area</h2><p>{B}</p><p hidden>Not public</p>")),section(&format!("<h2>2. How to apply</h2><p>{C}</p><p>{C}</p><p>{B}</p>")));
    let text = parse(&html, "en").text;
    assert!(!parse(
        &html.replace("class='sub-title'", "hidden class='sub-title'"),
        "en"
    )
    .text
    .contains("Service begins"));
    assert!(
        text.contains("Service begins on March 15")
            && text.contains(A)
            && text.contains(C)
            && !text.contains("Not public"),
        "{text}"
    );
}
#[test]
fn prose_around_dominant_table() {
    let html=format!("<div class='article-reader_content__xyz'><div class='article-reader_text__xyz prose'><p>{A}</p><div class='article-reader_tableScroll__xyz'><table>{}</table></div><p>{C}</p><p hidden>Not public</p></div></div>","<tr><td><p>The official amount of money for the year 2026 is 218 dollars.</p></td></tr>".repeat(12));
    let text = parse(&html, "en").text;
    assert!(
        text.contains(A)
            && text.contains("218")
            && text.contains(C)
            && !text.contains("Not public"),
        "{text}"
    );
}
#[test]
fn linked_timeline_with_source() {
    let html=format!("<div id='main_body'><div class='detail_free'><p>{A}</p><p>{B}</p><p>９月２日｜報告</p><ul><li>議会改革PTから議長へ中間答申がなされるとともに、<a href='/report'>知事会見で新しい条例の制定及び職員倫理規則の改正を発表しました</a>。<br><a href='/data.pdf'>中間答申について [PDFファイル／276KB]</a></li></ul><p>{C}</p></div></div>");
    let text = parse(&html, "en").text;
    assert!(!parse(&html.replace("<li>", "<li hidden>"), "en")
        .text
        .contains("議会改革PT"));
    assert!(text.contains("議会改革PT"), "{text}");
}
