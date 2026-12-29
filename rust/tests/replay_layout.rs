use emalpha_newspaper::parse;
#[test]
fn ad_and_social_columns_still_require_a_real_story() {
    let first = "The city council has agreed to open the new park to the public this summer after a long debate.";
    let last = "The park will have a new playground and a footpath to the town centre when it opens in July.";
    let body = format!("<p>{first}</p><div class='ad'><p>Sponsored</p></div><p>{last}</p>");
    for page in [
        format!("<article><div class='post-content'><div class='floating-ad-container'>{body}</div></div></article>"),
        format!("<article><section class='d-the-article__main d-main-social-container d-main-social-container--alt d-main-social-container--grayscale'><div class='js-content-single-text'>{body}</div></section></article>"),
    ] {
        let page = format!(r#"<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":"True"}}</script><p>Updated today.</p>{page}"#).replace("True",if page.contains("floating-ad-container") {"True"} else {"true"});
        let visible=parse(&page,"en").text;
        assert!(visible.starts_with(first)&&visible.ends_with(last));
        let slot=page.replace("class='ad'","class='ad' data-ad-slot='inline'");
        assert_eq!(parse(&slot, "en").text, format!("{first}\n\n{last}"));
        for variant in [
            page.replace("post-content", "other").replace("js-content-single-text", "other"),
            page.replace(last, "Short."),
        ] {
            let text=parse(&variant,"en").text;
            if page.contains("floating-ad-container") {
                assert!(text.starts_with(first));
                assert_eq!(text,parse(&variant.replace("floating-ad-container","column"),"en").text);
            } else {
                assert!(!text.contains(first));
            }
        }
        for excluded in [
            page.replace("<article>", "<article class='premium'>"),
            page.replace("True","False").replace("true","false"),
            page.replace("<article>", "<article hidden>"),
        ] {
            assert!(!parse(&excluded, "en").text.contains(first),"{excluded}");
        }
    }
}
