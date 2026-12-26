use emalpha_newspaper::article_response::parse_response;
use serde_json::{json, Value};

const PAGE: &str = "https://news.example/economy/trade";
const GOV: &str = "https://parliament.gov.uz/en/news/trade";
const BODY: &str =
    "The ministry announced a twelve percent rise in annual trade as regional exports climbed.";
const DATE: &str = "2026-11-17T14:46:51+05:00";
fn post() -> Value {
    json!({"id":12,"type":"post","status":"publish","slug":"trade","link":format!("{PAGE}/"),
       "title":{"rendered":"Trade &amp; <em>exports</em>"},"date":DATE,
       "content":{"protected":false,"rendered":format!("<p>{BODY}</p>")}})
}
fn legislature() -> Value {
    json!({"id":9960,"is_active":true,"slug":"trade","title":"","pub_date":DATE,
        "content":format!("<p>{BODY}</p>"),"url":null,
        "similar_posts":[{"title":"Other report","content":"Unrelated text."}]})
}

#[test]
fn published_wordpress_post() {
    let a = parse_response(&post().to_string(), PAGE, "fr").unwrap();
    assert_eq!(a.title, "Trade & exports");
    assert_eq!(a.text, BODY);
    assert_eq!(a.publish_date.as_deref(), Some(DATE));
    assert_eq!(a.language, "fr");
}
#[test]
fn public_legislature_post_with_blank_headline() {
    let a = parse_response(&legislature().to_string(), GOV, "").unwrap();
    assert_eq!(a.text, BODY);
    assert!(a.title.is_empty());
    assert_eq!(a.publish_date.as_deref(), Some(DATE));
}
#[test]
fn reject_mismatches_restrictions_and_noise() {
    for url in [
        "https://elsewhere.example/economy/trade",
        "https://news.example/about/trade",
        "https://news.example/economy/trade?preview=true",
        "https://user@news.example/economy/trade",
    ] {
        assert!(
            parse_response(&post().to_string(), url, "").is_none(),
            "{url}"
        );
    }
    for change in [
        json!({"status":"draft"}),
        json!({"content":{"protected":false,"rendered":format!("<p hidden>{BODY}</p>")}}),
        json!({"content":{"protected":false,"rendered":format!("<script type='application/json'>{BODY}</script>")}}),
        json!({"title":{"rendered":"<span hidden>Secret</span>"}}),
        json!({"slug":""}),
        json!({"slug":"other"}),
        json!({"content":{"rendered":BODY}}),
        json!({"type":"page"}),
        json!({"isPremium":true}),
        json!({"password":"required"}),
        json!({"title":{"rendered":"  "}}),
        json!({"content":{"protected":true,"rendered":BODY}}),
        json!({"content":{"protected":false,"rendered":format!("<p class='paywall'>{BODY}</p>")}}),
    ] {
        let mut p = post();
        p.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        assert!(
            parse_response(&p.to_string(), PAGE, "").is_none(),
            "{change}"
        );
    }
    for url in [
        PAGE,
        "https://parliament.gov.uz/en/news/",
        "https://parliament.gov.uz/en/news/other",
        "https://parliament.gov.uz/en/other/trade",
    ] {
        assert!(
            parse_response(&legislature().to_string(), url, "").is_none(),
            "{url}"
        );
    }
    for change in [
        json!({"is_active":false}),
        json!({"title":"<span hidden>Secret</span>"}),
        json!({"isPreview":true}),
        json!({"slug":""}),
        json!({"pub_date":"invalid"}),
        json!({"accessLevel":"premium"}),
        json!({"url":PAGE}),
        json!({"status":"draft"}),
    ] {
        let mut p = legislature();
        p.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        assert!(
            parse_response(&p.to_string(), GOV, "").is_none(),
            "{change}"
        );
    }
}

#[test]
fn only_follow_the_matching_declaration_when_empty() {
    use emalpha_newspaper::{inspect, parse_with_cache};
    let head = r#"<link rel="alternate" type="application/json" href="/wp-json/wp/v2/posts/12">"#;
    let target = "https://news.example/wp-json/wp/v2/posts/12";
    let response = post().to_string();
    assert_eq!(inspect(head, PAGE, "en").links, [target]);
    let a = parse_with_cache(head, PAGE, "en", |key| {
        assert_eq!(key, target);
        Some(&response)
    });
    assert_eq!(a.text, BODY);
    let bad = response.replace("\"id\":12", "\"id\":13");
    assert!(parse_with_cache(head, PAGE, "en", |_| Some(&bad))
        .text
        .is_empty());
    let visible = format!("{head}<article><p>{BODY}</p></article>");
    assert_eq!(
        parse_with_cache(&visible, PAGE, "en", |_| panic!("already extracted")).text,
        BODY
    );
    assert!(parse_with_cache(head, PAGE, "en", |_| None).text.is_empty());
    assert!(parse_with_cache(
        &head.replace("/wp-json", "https://other.example/wp-json"),
        PAGE,
        "en",
        |_| panic!("foreign link")
    )
    .text
    .is_empty());
}
