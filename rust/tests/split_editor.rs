use emalpha_newspaper::parse;
const INTRO:&str="<p data-path-to-node='5'>The Ministry of Agriculture announced on November 26 that global production had grown by one percent every year.</p>";
const LONG:&str="<p>The government will continue to work with all the regional agencies to improve the quality of production for the next five years.</p>";
#[test]
fn report_with_reproduced_document() {
    let h=format!("<article class='type-post'><div class='entry-content'>{INTRO}<h1 class='art-title'>The official report</h1><div class='art-con'><div><div><div>{}</div></div></div></div></div></article>",LONG.repeat(12));
    check(&h);
}
#[test]
fn one_editor_document_across_widgets() {
    let widget = |s: &str| {
        format!("<div class='elementor-widget-shortcode'><div class='elementor-widget-container'><div class='elementor-shortcode'>{s}</div></div></div>")
    };
    let h=format!("<div class='elementor-widget-wrap'>{}{}{}</div>",widget(INTRO),widget("<p><a href='foo'>Unrelated sidebar item</a></p>"),widget(&format!("<ul><li><p data-path-to-node='7,0,0'>The report includes trade data for all the regional governments in the country.</p>{}</li></ul>",LONG.repeat(12))));
    check(&h);
}
fn check(h: &str) {
    let t = parse(h, "en").text;
    assert!(
        t.contains("November 26") && t.contains("regional agencies") && !t.contains("Unrelated"),
        "{t}"
    );
}
