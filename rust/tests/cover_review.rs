use emalpha_newspaper::parse;

#[test]
fn visible_cover_summary_matches_the_story_description() {
    let lead =
        "A group of students asked the city to improve access to books in their neighborhood.";
    let first = "The board voted on Monday to build a branch of the public library.";
    let second = "The mayor said it would be a place where children could learn and read.";
    let page = format!(
        "<meta property='og:description' content='{lead}'>\
         <div><div><div class='cover-wrapper'><div><p>{lead}</p>\
         <p>Monday at noon</p></div></div></div>\
         <section id='postArticle'><div><div><p>{first}</p><p>{second}</p></div></div></section></div>"
    );
    assert_eq!(
        parse(&page, "en").text,
        format!("{lead}\n\n{first}\n\n{second}")
    );
    let repeated = page.replace(first, lead);
    assert_eq!(parse(&repeated, "en").text, format!("{lead}\n\n{second}"));
    for other in [
        page.replace("content='A group", "content='Another group"),
        page.replace("class='cover-wrapper'", "class='cover-wrapper' hidden"),
        page.replace("og:description", "other"),
        page.replace("cover-wrapper", "other"),
        page.replace("postArticle", "other"),
    ] {
        assert_eq!(parse(&other, "en").text, format!("{first}\n\n{second}"));
    }
}
