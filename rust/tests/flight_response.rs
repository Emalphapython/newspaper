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

fn line_break_page(body: &str, external: bool) -> String {
    let props = json!({"articleId":"a6","initialArticleResponse":{
        "id":"a6","title":TITLE,"publishedAt":"2026-12-21T10:44:00Z",
        "isExternalContent":external,"body":"$ab"
    }});
    let root = json!([["$", "$7", null, props]]);
    let wire = json!(format!("ab:T{:x},{body}1:{root}\n", body.len()));
    format!(
        r#"<meta property="og:description" content="{LEAD}"><meta property="og:title" content="{TITLE}"><meta property="og:url" content="{URL}"><h1>{TITLE}</h1><script>self.__next_f.push([1,{wire}])</script>"#
    )
}

const LEAD: &str =
    "市は十二月二十一日、台風による被害で閉鎖していた市立図書館を来年三月に再開すると発表した。";
const END: &str =
    "屋根と窓の修理を終えた後、二階の学習室も午前九時から午後六時まで利用できるようになる。";

#[test]
fn published_line_break_story_keeps_the_payoff_and_rejects_a_teaser() {
    let body = format!(
        r#"<img src="/image.jpg">{LEAD}<br/><br>市の発表によると改修費用は五千万円で、自治体の補助金を活用する。<br>{END}"#
    );
    let html = line_break_page(&body, false);
    let parse = |page: &str| parse_with_url(page, URL, "ja").text;
    let text = parse(&html);
    assert!(
        text.starts_with(LEAD) && text.contains("五千万円") && text.ends_with(END),
        "{text}"
    );
    for bad in [
        html.replace("og:description", "summary"),
        html.replacen(LEAD, END, 1),
        html.replace("2026-12-21T10:44:00Z", "draft"),
        line_break_page(&body, true),
        line_break_page(&format!("{LEAD}<br><br>続きを見る…"), false),
        line_break_page(&format!("{body}<a href='/other'>別の記事</a>"), false),
        line_break_page(&format!("{body}<div hidden>別の記事</div>"), false),
        line_break_page(&format!("<aside>{body}</aside>"), false),
    ] {
        assert!(parse(&bad).is_empty(), "{}", parse(&bad));
    }
}

#[test]
fn a_navigation_label_never_displaces_selected_reporting() {
    let page = line_break_page(&format!("{LEAD}<br>{END}<br>{STORY}"), false);
    let budget = "市は今日、議会で本年度予算を承認した。市長は翌月から工事を開始すると述べた。";
    let html =
        format!("{page}<article><p>{budget}</p></article><div class='navigation_details'></div>");
    assert_eq!(parse_with_url(&html, URL, "ja").text, budget);
}

#[test]
fn line_break_recovery_requires_active_unambiguous_public_records() {
    let html = line_break_page(&format!("{LEAD}<br>{END}<br>{STORY}"), false);
    assert!(parse_with_url(&html, URL, "ja").text.contains(END));
    for bad in [
        html.replace("<h1>", "<article class='subscription-only'><h1>"),
        html.replace("<h1>", "<h1 data-restricted='true'>"),
        html.replace("<h1>", "<h1 data-page-url='https://example.org/other'>"),
        html.replace("<h1>", "<h1><a href='/other'>"),
        html.replace(
            "<script>",
            r#"<meta property="og:description" content="Other"><script>"#,
        ),
        html.replace("1:[[", "ab:[["),
        html.replace(
            r#"\"isExternalContent\":false"#,
            r#"\"requiresLogin\":true"#,
        ),
        html.replace(r#"\"articleId\":"#, r#"\"data-paid\":true,\"articleId\":"#),
        line_break_page(
            &format!("{LEAD}<br>https://example.org/first<br>https://example.org/second"),
            false,
        ),
    ] {
        assert_ne!(html, bad);
        assert!(!parse_with_url(&bad, URL, "ja").text.contains(END));
    }
}

#[test]
fn canonical_spelling_and_a_matching_relative_path_do_not_hide_reporting() {
    for rel in ["canonical", "alternate Canonical", "CANONICAL "] {
        let story = page("a6", false);
        let html = format!("<link rel='{rel}' href='/news/a6'>{story}");
        assert!(parse_with_url(&html, URL, "en").text.contains(STORY));
        assert!(parse_with_url(
            &html.replace("href='/news/a6'", "href='/news/b7'"),
            URL,
            "en"
        )
        .text
        .is_empty());
    }
}

#[test]
fn bare_lines_do_not_override_a_restricted_parent_or_separate_article_declaration() {
    let html = line_break_page(&format!("{LEAD}<br>{END}<br>{STORY}"), false);
    let bad = format!(
        r#"<script type="application/ld+json">{{"@graph":[{{"@type":"NewsArticle","headline":"{TITLE}","url":"{URL}","requiresLogin":true}}]}}</script>{html}"#
    );
    let wrapped = html
        .replace(
            "1:[[",
            r#"1:[[\"$\",\"$1\",null,{\"className\":\"subscription-only\",\"children\":[["#,
        )
        .replace(r#"}]]\n"#, r#"}]]}]]\n"#);
    let open = wrapped.replace(r#"\"className\":\"subscription-only\","#, "");
    assert!(parse_with_url(&open, URL, "ja").text.contains(END));
    for page in [wrapped, bad] {
        assert!(parse_with_url(&page, URL, "ja").text.is_empty());
    }
}

#[test]
fn use_the_published_time_only_for_the_verified_recovery() {
    let html = line_break_page(&format!("{LEAD}<br>{END}<br>{STORY}"), false);
    let article = parse_with_url(&html, URL, "ja");
    assert!(article.text.contains(END));
    assert_eq!(
        article.publish_date.as_deref(),
        Some("2026-12-21T10:44:00+00:00")
    );
    let visible = format!("{html}<article><p>{STORY}</p></article>");
    let visible = parse_with_url(&visible, URL, "ja");
    assert_eq!(visible.text, STORY);
    assert_eq!(visible.publish_date, None);
}
