use emalpha_newspaper::parse;
const A:&str="The council has approved the budget for a railway line between the city and its neighbouring district.";
const B: &str = "The construction work is expected to start on the first day of spring next year.";
#[test]
fn single_blog_column() {
    let page=format!("<div class='blog-single sidebar'><h1>Railway project</h1><div><p>{A}</p><p>{B}</p><p>{B}</p></div></div>");
    assert!(parse(&page, "en").text.contains(A));
    assert!(!parse(&page.replace("blog-single", "other"), "en")
        .text
        .contains(A));
}
#[test]
fn completed_story_replaces_loading_status() {
    let page = format!(
        r#"<article><p>লোড হচ্ছে...</p></article><!--$?--><template id="B:1"></template><div hidden id="S:2"><article><p>{A}</p></article></div><script>$RC("B:1","S:2")</script>"#
    );
    assert_eq!(parse(&page, "bn").text, A);
}
#[test]
fn headline_and_description_in_video_caption() {
    let page=format!("<meta property='og:title' content='Railway news'><meta property='og:description' content='{A} {B}'><main><div class='video-caption'><h1>Railway news</h1><p>{A} {B}</p></div><div><p>{B}</p></div></main>");
    assert!(parse(&page, "en").text.contains(A));
    assert!(!parse(&page.replace("<main>", "<main hidden>"), "en")
        .text
        .contains(A));
}
#[test]
fn visible_flash_between_headline_and_questions() {
    let page=format!("<meta property='og:description' content='{A} {B}'><main><div><div><h1>Railway news</h1><div class='article-flash'>{A} {B}</div></div></div><div>{}</div></main>",format!("<p>{B}</p>").repeat(4));
    assert!(parse(&page, "en").text.contains(A));
}
