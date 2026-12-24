use emalpha_newspaper::parse_with_url;
use serde_json::json;

const TITLE: &str = "City to reopen library";
const URL: &str = "https://example.org/news/a6";
const STORY: &str =
    "The public library will reopen in March after repairs to the roof and the windows.";
fn page(id: &str, restricted: bool) -> String {
    let body = format!("<p>{STORY}</p><p>市が発表した。</p>");
    let props = json!({"articleId": "a6", "initialArticleResponse":{
        "id":id,"title":TITLE,"publishedAt":"2026-12-21T10:44:00Z","body":"$ac",
        "requiresRegistration":restricted,"related":[{"title":"Wrong story"}]
    }});
    let root = json!([["$","$7",null,{"children":["$","$L2",null,props]}]]);
    let wire = json!(format!(
        ":HL[\"/style.css\",\"style\"]\nac:T{:x},{body}1:{root}\n",
        body.len()
    ));
    format!(
        r#"<meta property="og:url" content="{URL}"><meta property="og:title" content="{TITLE} | Local"><h1>{TITLE}</h1><script>self.__next_f.push([1,{wire}])</script>"#
    )
}
#[test]
fn flight_response_is_bound_to_current_story() {
    let html = page("a6", false);
    let parse = |h: &str| parse_with_url(h, URL, "en").text;
    let body = parse(&html);
    assert!(body.contains(STORY), "{body}");
    assert!(!body.contains("Wrong story"));
    for bad in [
        html.replace("2026-12-21T10:44:00Z", "nonsense"),
        html.replace("2026-12-21T10:44:00Z", "2026-02-30T12:00:00Z"),
        page("a6", true),
        page("a7", false),
        html.replace("$ac", "$ff"),
        html.replace(":HL", ":INVALID"),
        html.replace("<h1>", "<h1 hidden>"),
        html.replace("<h1>City", "<h1>Other"),
        html.replace(URL, "https://example.org/news/b7"),
    ] {
        assert!(parse(&bad).is_empty());
    }
}

#[test]
fn heading_in_streamed_segment_requires_completion() {
    let html = page("a6", false)
        .replace(
            "<h1>",
            r#"<!--$?--><template id="B:1"></template><!--/$--><div hidden id="S:1"><h1>"#,
        )
        .replace("</h1>", "</h1></div>");
    assert!(parse_with_url(&html, URL, "en").text.is_empty());
    let complete = format!(r#"{html}<script>$RC("B:1","S:1")</script>"#);
    assert!(parse_with_url(&complete, URL, "en").text.contains(STORY));
}

#[test]
fn inline_flight_body_requires_the_same_identity_and_access_checks() {
    for (id, restricted, expected) in [
        ("a6", false, true),
        ("a7", false, false),
        ("a6", true, false),
    ] {
        let html = page(id, restricted).replace(
            "$ac",
            "<p>市長は図書館を再開すると発表した。</p><p>工事は三月に終了する。</p>",
        );
        let text = parse_with_url(&html, URL, "ja").text;
        assert_eq!(text.contains("図書館"), expected);
        assert!(!text.contains(STORY));
    }
}
