use emalpha_newspaper::parse_with_url;
const URL: &str = "https://press.example/news/42";
const START: &str =
    "The central bank published a new report on rising food prices in the capital on Monday.";
const END: &str =
    "The report also showed that fuel prices were lower than in the previous quarter.";
fn page() -> String {
    format!(
        r##"<title>Example News</title><meta property="og:type" content="article"><meta property="og:url" content="{URL}"><link rel="canonical" href="{URL}"><meta property="og:title" content="Bank reports changes in food prices"><meta property="og:description" content="{START}">
<main><h2 id="articleTitle"></h2><div id="articleContents" style="display: none;"><p>{START}</p><figure>Credit</figure><p>{END}</p><p>{END} Further results are expected on Tuesday.</p></div>
<script>
var key = "42";
$(document).ready(function () {{
if("S" == "S") {{
const articleEnc = decodeURIComponent("opaque");
ArticleAjaxListener.init(articleEnc);
}} else {{
alert("Denied");
$("#articleContents").html("");
location.href="/";
}}
}});
</script></main>"##
    )
}
#[test]
fn explicit_success_and_matching_intro() {
    let a = parse_with_url(&page(), URL, "en");
    assert_eq!(
        a.text,
        format!("{START}\n\n{END}\n\n{END} Further results are expected on Tuesday.")
    );
    assert_eq!(a.title, "Bank reports changes in food prices");
}
#[test]
fn ambiguous_or_restricted_staging_remains_hidden() {
    for s in [
        page().replace("opaque", "%zz"),
        page().replace("opaque", "%FF"),
        page().replace("if(\"S\"", "if(\"F\""),
        page().replace("if(", "if(false) return; if("),
        page().replace("var key = \"42\"", "var key = \"41\""),
        page().replace("<main>", "<main class='paywall'>"),
        page().replace("<main>", "<main data-access='paid'>"),
        page().replace("<main>", "<main hidden>"),
        page().replace("<main>", "<main><script>hide('#articleContents')</script>"),
        page().replace("<main>", "<main><div id='articleContents' hidden></div>"),
        page().replace("<p>", "<p class='ad'>"),
        page().replace("<p>", "<p hidden>"),
        page().replace("<p>", "<p>Different text "),
        page().replace("<script>", "<script nomodule>"),
        page()
            .replace("<script>", "<template><script>")
            .replace("</script>", "</script></template>"),
        page().replace("<script>", "<script type='text/plain'>"),
        page().replace(
            "<main>",
            "<main><meta itemprop='isAccessibleForFree' content='false'>",
        ),
    ] {
        assert!(parse_with_url(&s, URL, "en").text.is_empty())
    }
}

#[test]
fn approved_story_keeps_plain_emphasis_but_rejects_hidden_or_nested_content() {
    let heading = "지역별 물가 변동";
    let html = page().replace(
        "<figure>Credit</figure>",
        &format!("<p><strong>{heading}</strong></p>"),
    );
    let article = parse_with_url(&html, URL, "ko");
    assert_eq!(
        article.text,
        format!("{START}\n\n{heading}\n\n{END}\n\n{END} Further results are expected on Tuesday.")
    );
    for invalid in [
        html.replace("<strong>", "<strong hidden>"),
        html.replace("<strong>", "<strong data-access='paid'>"),
        html.replace("<strong>", "<strong class='restricted'>"),
        html.replace(heading, "<span>Private</span>"),
        html.replace("strong>", "a>"),
        html.replace("if(\"S\"", "if(\"F\""),
    ] {
        assert!(parse_with_url(&invalid, URL, "ko").text.is_empty());
    }
}
