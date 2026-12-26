use emalpha_newspaper::parse;
use serde_json::json;
const TITLE: &str = "Council approves library plans";
const STORY: &str = "The council approved plans for a new library in the town centre on Monday after a lengthy debate.";
fn page(reference: bool) -> String {
    let html = format!(
        "<html><body><p>{STORY}</p>\n<p>Construction will start in March.</p></body></html>"
    );
    let text = if reference {
        format!("a:T{:x},{html}", html.len())
    } else {
        String::new()
    };
    let content = if reference { "$a" } else { &html };
    let data = json!({"status":"published","code":"library","title":TITLE,"content":content});
    let row = json!([["$","$L1",null,{"article_code":"library","articleInfo":{"data":data}}]]);
    let chunk = json!(format!("{text}2:{row}\n"));
    format!(
        r#"<title>{TITLE}</title><meta property="og:title" content="{TITLE}"><script>self.__next_f.push([1,{chunk}])</script>"#
    )
}
#[test]
fn published_flight_article_requires_identity_and_access() {
    for reference in [false, true] {
        let html = page(reference);
        assert_eq!(
            parse(&html, "en").text,
            format!("{STORY}\n\nConstruction will start in March.")
        );
        for bad in [
            html.replace("published", "draft"),
            html.replacen(TITLE, "Council approves bus plans", 2),
            html.replace("article_code", "alternate"),
            format!("<div class='paywall'></div>{html}"),
            html.replace(
                "published",
                r#"published\",\"isLocked\":true,\"other\":\"x"#,
            ),
        ] {
            assert_eq!(parse(&bad, "en").text, "");
        }
    }
    assert_eq!(parse(&page(true).replace("a:T", "a:T1"), "en").text, "");
}

#[test]
fn flight_declared_destination_and_sponsorship_must_agree() {
    use emalpha_newspaper::parse_with_url;
    let url = "https://example.org/article/library";
    for reference in [false, true] {
        let source = page(reference);
        assert!(parse_with_url(&source, url, "en").text.contains(STORY));
        for attr in [
            r#"url\":\"https://example.org/other\""#,
            r#"sponsored\":true"#,
        ] {
            let html = source.replace(
                "published",
                &format!(r#"published\",\"{attr},\"other\":\"x"#),
            );
            assert!(parse_with_url(&html, url, "en").text.is_empty());
        }
    }
}

#[test]
fn restriction_on_parent_also_applies_to_story() {
    let html = page(true).replace(r#"articleInfo\":{"#, r#"articleInfo\":{\"locked\":1,"#);
    assert_ne!(html, page(true));
    assert!(parse(&html, "en").text.is_empty());
}

#[test]
fn nested_story_must_match_url_headline_and_lead() {
    use emalpha_newspaper::parse_with_url;
    let url = "https://example.org/details/42";
    let body = format!("&lt;p&gt;{STORY}&lt;/p&gt;&lt;p&gt;The library opens in March.&lt;/p&gt;");
    let row = json!(["$", "div", null, {"children":[["$","$L2",null,{"newsData":{"n_head":TITLE,"n_id":42,"n_details":"$a","n_status":3,"deleted_at":null}}]]}]);
    let chunk = json!(format!("a:T{:x},{body}2:{row}\n", body.len()));
    let html = format!(
        r#"<title>{TITLE}</title><meta property="og:title" content="{TITLE}"><meta property="og:url" content="{url}"><meta property="og:description" content="{STORY}"><script>self.__next_f.push([1,{chunk}])</script>"#
    );
    assert!(parse_with_url(&html, url, "en")
        .text
        .contains("opens in March"));
    let feed =
        "<article><p>The mayor announces an election in the capital next week.</p></article>";
    assert!(parse_with_url(feed, url, "en").text.contains("mayor"));
    let selected = parse_with_url(&format!("{html}{feed}"), url, "en");
    assert!(selected.text.contains("opens in March"));
    assert!(!selected.text.contains("mayor"));
    for bad in [
        html.replace(r#"n_id\":42"#, r#"n_id\":54"#),
        html.replacen(STORY, "Unrelated news", 1),
        html.replace(r#"n_status\":3"#, r#"n_status\":0"#),
        html.replacen(TITLE, "Other", 2),
    ] {
        assert!(parse_with_url(&bad, url, "en").text.is_empty());
    }
}
