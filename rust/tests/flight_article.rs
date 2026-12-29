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
        html.replace(r#"n_status\":3"#, r#"n_status\":3,\"isPrivate\":true"#),
        html.replacen(TITLE, "Other", 2),
    ] {
        assert!(parse_with_url(&bad, url, "en").text.is_empty());
    }
}

const URL: &str = "https://example.org/news/57";
const RESULT: &str = "Funding will cover 14 branches.";
const OTHER: &str = "A neighbouring town is building a new concert hall this spring.";

fn formatted_news(open: &str, details: &str, properties: serde_json::Value) -> String {
    let encoded = format!("<p {open}>{STORY}</p><p {open}>{details}</p>")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
    let mut article =
        json!({"n_head":TITLE, "n_id":57, "n_status":3, "deleted_at":null, "n_details":"$a"});
    article
        .as_object_mut()
        .unwrap()
        .extend(properties.as_object().unwrap().clone());
    let row = json!(["$","div",null,{"children":[
        ["$","$L3",null,{"newsData":{"n_head":"Sports","n_id":58,"n_status":3,"n_details":"$b"}}],
        ["$","$L2",null,{"newsData":article}]
    ]}]);
    let related = format!("&lt;p&gt;{OTHER}&lt;/p&gt;");
    let wire = json!(format!(
        "a:T{:x},{encoded}b:T{:x},{related}2:{row}\n",
        encoded.len(),
        related.len()
    ));
    format!(
        r#"<title>{TITLE}</title><meta property="og:title" content="{TITLE}"><meta property="og:url" content="{URL}"><meta property="og:description" content="{STORY}"><script>self.__next_f.push([1,{wire}])</script>
        <div><p>{OTHER}</p><p>Weather warnings for the coast remain in effect on Monday.</p></div>"#
    )
}

#[test]
fn alignment_and_inline_formatting_preserve_the_verified_report() {
    use emalpha_newspaper::parse_with_url;
    for alignment in ["text-align:justify", "text-align: left;"] {
        for inline in [
            "<br>",
            "<em>Library update.</em>",
            "<strong>Library update.</strong>",
        ] {
            let detail = format!("The city will finish construction by June.{inline}{RESULT}");
            let html = formatted_news(&format!(r#"style="{alignment}""#), &detail, json!({}));
            let text = parse_with_url(&html, URL, "en").text;
            assert!(text.starts_with(STORY), "{text}");
            assert!(text.contains(RESULT), "{text}");
            assert!(!text.contains(OTHER));
            if inline == "<br>" {
                assert!(!text.contains("June.Funding"));
            }
        }
    }
}

#[test]
fn a_complete_report_can_extend_but_never_replace_conflicting_visible_prose() {
    use emalpha_newspaper::parse_with_url;
    let section = "The project has been delayed since last year because of construction costs. The proposal now includes an extra grant from the government.";
    let tail = format!("{section}<br>{RESULT}");
    let stored = formatted_news(r#"style="text-align:justify""#, &tail, json!({}));
    let (head, _) = stored.split_once("<div><p>").unwrap();
    let visible = |s| format!("{head}<article><p>{s}</p></article>");
    let only_middle = parse_with_url(&visible(section), URL, "en").text;
    assert!(only_middle.starts_with(STORY));
    assert_eq!(only_middle.matches(section).count(), 1);
    assert!(only_middle.contains(RESULT));
    let updated = section.replace("extra grant", "larger loan");
    let newer = parse_with_url(&visible(&updated), URL, "en").text;
    assert!(newer.contains(&updated));
    assert!(!newer.contains(RESULT));
    let correction =
        "The council withdrew its approval. The project will no longer receive funding.";
    let marked = format!("{head}<article><h1>{TITLE}</h1><p>{correction}</p></article>");
    let updated = parse_with_url(&marked, URL, "en").text;
    assert!(updated.contains(correction), "{updated}");
    assert!(!updated.contains(RESULT));
}

#[test]
fn formatting_cannot_override_identity_visibility_or_publication_checks() {
    use emalpha_newspaper::parse_with_url;
    let aligned = r#"style="text-align:justify""#;
    let detail = format!("Budget report.<br>{RESULT}");
    let valid = formatted_news(aligned, &detail, json!({}));
    for change in [
        json!({"n_id":58}),
        json!({"n_head":"Other"}),
        json!({"n_status":0}),
        json!({"deleted_at":"2026-01-01"}),
        json!({"isPrivate":true}),
        json!({"isAccessibleForFree":false}),
        json!({"n_details":"$c"}),
    ] {
        let html = formatted_news(aligned, &detail, change);
        assert!(!parse_with_url(&html, URL, "en").text.contains(RESULT));
    }
    for html in [
        valid.replace(r#"\"children\":["#, r#"\"isPrivate\":true,\"children\":["#),
        valid.replace(r#"\"children\":["#, r#"\"isDeleted\":true,\"children\":["#),
        valid.replace("a:T", "a:null\\na:T"),
        valid.replace("a:T", "a:T0,0:T"),
        valid.replacen(
            STORY,
            "A different story was published in this space on Monday.",
            1,
        ),
        valid.replace(URL, "https://example.org/news/58"),
        format!(r#"<link rel="canonical" href="https://example.org/news/58">{valid}"#),
        formatted_news(
            r#"style="text-align:justify;display:none""#,
            &detail,
            json!({}),
        ),
        formatted_news("hidden", &detail, json!({})),
        formatted_news(aligned, &format!("<em hidden>{RESULT}</em>"), json!({})),
    ] {
        assert!(!parse_with_url(&html, URL, "en").text.contains(RESULT));
    }
    assert!(!parse_with_url(&valid, "https://example.org/news/58", "en")
        .text
        .contains(RESULT));
}
