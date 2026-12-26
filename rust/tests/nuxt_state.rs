use emalpha_newspaper::parse_with_url;

const URL: &str = "https://example.org/news/timber";
const STORY: &str = "Sales of locally produced timber rose four percent in May after the new mill opened.\n\nThe company expects to hire sixty more employees before the end of the year.";
const STATE: &str = r#"[["ShallowReactive",1],{"data":2,"path":4,"serverRendered":10},["ShallowReactive",3],
{"news-timber":5},"/news/timber",{"status_code":6,"message":7,"data":8},200,"Success",
{"slug":9,"title":11,"type":12,"publish_at":13,"body":14,"meta_description":15},
"timber",true,"Mill adds jobs","NEWS","2026-06-04T12:30:00Z",
"<p style='text-align: justify'>Sales of locally produced timber rose four percent in May after the new mill opened.</p><p>The company expects to hire sixty more employees before the end of the year.</p>",
"Monthly report",false]"#;
fn page(state: &str) -> String {
    format!(
        r#"<link rel="canonical" href="{URL}"><meta property="og:url" content="{URL}">
<meta property="og:type" content="article"><meta property="og:title" content="Mill adds jobs | Business">
<meta property="og:site_name" content="Business"><meta property="og:image:alt" content="Mill adds jobs">
<meta property="og:description" content="Monthly report">
<script type="application/json" data-nuxt-data="nuxt-app" id="__NUXT_DATA__">{state}</script>"#
    )
}
#[test]
fn published_story_in_indexed_response() {
    assert_eq!(parse_with_url(&page(STATE), URL, "").text, STORY);
}
#[test]
fn reject_conflicting_or_unsafe_routes() {
    for state in [
        STATE.replace("news-timber", "related"),
        STATE.replace("news-timber", "news-other"),
        STATE.replace("Mill adds jobs", "Unrelated heading"),
        STATE.replace("200", "401"),
        STATE.replace("\"data\":2", "\"data\":0"),
        STATE.replace("\"data\":8", "\"data\":5555"),
        STATE.replace("\"type\":12", "\"isPaid\":10,\"type\":12"),
        STATE.replace("\"type\":12", "\"isAccessibleForFree\":16,\"type\":12"),
        STATE.replace("\"data\":8", "\"draft\":10,\"data\":8"),
        STATE.replace("text-align: justify", "display:none"),
        STATE.replace("<p>", "<p hidden>"),
        STATE.replace("<p>", "<p><aside>Related articles</aside>"),
        STATE.replace("NEWS", "AD"),
        STATE.replace("text-align: justify", "opacity:0"),
        STATE.replace("2026-06-04T12:30:00Z", "T"),
        STATE.replace("\"type\":12", "\"is_paid\":10,\"type\":12"),
        STATE.replace("\"type\":12", "\"status\":12,\"type\":12"),
        STATE.replace("\"type\":12", "\"url\":4,\"type\":12"),
    ] {
        assert!(
            parse_with_url(&page(&state), URL, "").text.is_empty(),
            "{state}"
        );
    }
    assert!(
        parse_with_url(&page(STATE), "https://example.org/news/other", "")
            .text
            .is_empty()
    );
}
