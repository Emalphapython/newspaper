use emalpha_newspaper::parse;
const LEAD: &str =
    "The city purchased the land for the new terminal after several rounds of public consultation.";
#[test]
fn supplements_cannot_replace_the_report() {
    let noise="<p>The other event takes place on the next day and will be open to the public at a cost of two dollars.</p>".repeat(8);
    let links = "<a href='/new'>Other events</a><a href='/old'>Previous events</a>";
    for widget in [
        format!("<div id='consent-modal'>{noise}<button>Yes</button></div>"),
        format!(
            "<div class='item references'><ol class='references-list'><li>{noise}</li></ol></div>"
        ),
        format!("<div class='recommend_news'>{noise}{links}</div>"),
        format!("<div class='col hidden--phone aside'>{noise}{links}</div>"),
        format!("<div class='bottom-wrapper'>{noise}{links}Copyright © 2026</div>"),
        format!("<div><div data-module='faq' data-config-topic='currency'>{noise}</div></div>"),
    ] {
        let html = if widget.contains("data-module") {
            format!("<div><p>{LEAD}</p>{widget}</div>")
        } else {
            format!("<div><div class='abstract'><p>{LEAD}</p></div>{widget}</div>")
        };
        assert_eq!(parse(&html, "en").text, LEAD, "{widget}");
    }
}
