use emalpha_newspaper::parse;

const FIRST: &str = "The bridge reopened this morning after a year of work on its foundations.";
const LAST: &str = "The city will reopen the footpath on the south side of the river tomorrow.";

fn segment(id: u8, story: &str) -> String {
    format!(
        r#"<div hidden id="S:{id}"><p>{story}</p></div><script>$RC("B:{id}","S:{id}")</script>"#
    )
}

#[test]
fn completed_boundaries_follow_article_order() {
    let page = format!(
        r#"<body><article itemprop="articleBody"><!--$?--><template id="B:0"></template><!--/$--><!--$?--><template id="B:1"></template><!--/$--></article>{}{}"#,
        segment(1, LAST),
        segment(0, FIRST)
    );
    let plain = page.replace(r#" itemprop="articleBody""#, "");
    for article in [page, plain] {
        assert_eq!(parse(&article, "en").text, format!("{FIRST}\n\n{LAST}"));
    }
}

#[test]
fn standalone_access_flags_veto_stream_recovery() {
    let page = format!(
        r#"<body><!--$?--><template id="B:0"></template>{}<script>{{"isLocked":false,"accessLevel":"free"}}</script>"#,
        segment(0, FIRST)
    );
    assert_eq!(parse(&page, "en").text, FIRST);
    for restriction in [
        r#"{"isAccessibleForFree":0}"#,
        r#"{"isPremium":1}"#,
        r#"{"isPaid":true}"#,
        r#"{"locked":true}"#,
        r#"{"requiresSubscription":true}"#,
        r#"{"isLocked": true}"#,
        r#"{"accessLevel":"paid"}"#,
        r#"self.__next_f.push([1,"{\"isLocked\":true}"])"#,
        r#"self.__next_f.push([1,"{\"accessLevel\":\"subscriber\"}"])"#,
    ] {
        let blocked = format!("{page}<script>{restriction}</script>");
        assert_eq!(parse(&blocked, "en").text, "", "{restriction}");
    }
    for attr in ["data-access='paid'", "class='article-locked'"] {
        let blocked = page
            .replace("<p>", &format!("<article {attr}><p>"))
            .replace("</p>", "</p></article>");
        assert!(parse(&blocked, "en").text.is_empty());
    }
}

#[test]
fn unequal_boundary_scores_keep_both_sections() {
    let opening = format!("{FIRST} {FIRST} {FIRST}");
    let page = format!(
        r#"<body><article><!--$?--><template id="B:0"></template><!--/$--><!--$?--><template id="B:1"></template><!--/$--></article>{}{}"#,
        segment(1, LAST),
        segment(0, &opening)
    );
    assert_eq!(parse(&page, "en").text, format!("{opening}\n\n{LAST}"));
}
