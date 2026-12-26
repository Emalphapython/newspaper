use emalpha_newspaper::parse;
const LEAD: &str =
    "The December election will determine the new government for five years beginning next year.";
const A:&str="The region has a total of three hundred thousand eligible voters across more than a thousand polling stations.";
const B: &str =
    "The candidates will hold their closing rallies in the capital before the election next week.";
#[test]
fn prose_split_by_slot() {
    let html=format!("<article><blockquote>The election</blockquote><div><div class='prose before-ad'>{LEAD}<br><br>{A}</div><div class='ad'>Buy now!</div><div class='prose after-ad'>{B}<br><br>{A}</div></div></article>");
    let t = parse(&html, "en").text;
    assert!(
        t.contains(LEAD) && t.contains(B) && !t.contains("Buy now"),
        "{t}"
    );
}
#[test]
fn text_module_after_title() {
    let html=format!("<div class='et_pb_column'><div class='et_pb_text'><h1>Election</h1></div><div class='et_pb_text'><div class='et_pb_text_inner'><p>{LEAD}</p></div></div><div class='et_pb_image'></div><div class='et_pb_post_content'><p>{A}</p><p>{B}</p></div></div>");
    let t = parse(&html, "en").text;
    assert!(t.contains(LEAD) && t.contains(B), "{t}");
}
#[test]
fn grouped_wordpress() {
    let block = |s| {
        format!("<div class='group'><div><p class='wp-block-paragraph'>{s}</p><p class='wp-block-paragraph'>{A}</p></div></div>")
    };
    let html = format!(
        "<article><div class='entry-content'>{}<div class='ad'>Buy now</div>{}</div></article>",
        block(LEAD),
        block(B)
    );
    let t = parse(&html, "en").text;
    assert!(
        t.contains(LEAD) && t.contains(B) && !t.contains("Buy now"),
        "{t}"
    );
}
