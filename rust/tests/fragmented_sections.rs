use emalpha_newspaper::parse;

const A: &str =
    "The council has voted to increase the amount of money going to public housing this year.";
const B: &str =
    "The director says that 48.5 percent of the applicants could not buy a house without help.";
const C: &str =
    "The district is expected to raise its budget again in the spring of the next year.";
const HIDDEN: &str =
    "This information is hidden from the public and should not be in this article.";

#[test]
fn section_articles() {
    let row = |s: &str| {
        format!(
            "<div class='BlocksArticleBody-items block layoutWrap'>
           <article class='BlocksArticleFirstItem'>
             <div class='BlocksArticleFirstItem-body'><p>{s}</p><p hidden>{HIDDEN}</p></div>
           </article>
         </div>"
        )
    };
    let html = format!(
        "<article><div class='ArticlePage-articleBody'><div class='BlocksArticleBody-items'>
            {}<aside><p>A separate address from the mayor about a new business in the city center.</p></aside>{}{}
         </div></div></article>",
         row(A),row(B),row(C)
    );
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}\n\n{C}"));
}

#[test]
fn sibling_content_wrappers() {
    let row = |s: &str| {
        format!("<div><div><div class='Content_Content__123'><p>{s}</p><p hidden>{HIDDEN}</p></div></div></div>")
    };
    let html = format!("<article>{}{}{}</article>", row(A), row(B), row(C));
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}\n\n{C}"));
}

fn mixed_panels() -> String {
    let row =
        |s: &str| format!("<div><div><div class='Content_Content__123'>{s}</div></div></div>");
    let panels = [
        format!("<p>{A}</p>"),
        format!("<div><h2>Household finances</h2>{B}</div>"),
        format!("<div><ul><li>{C}</li><li hidden>{HIDDEN}</li></ul></div>"),
        "<p>The board will meet for a vote on the construction of the new road early in May.</p>".into(),
        "<p>Get <a href='/latest'>Latest News</a> Live on the site, along with Breaking News and Top Headlines from <a href='/business'>Business</a>, <a href='/economy'>Economy</a> and around the <a href='/world'>World</a>.</p>".into(),
    ];
    parse(
        &format!(
            "<article>{}</article>",
            panels.iter().map(|s| row(s)).collect::<String>()
        ),
        "en",
    )
    .text
}

#[test]
fn panels_with_nested_sections_and_lists() {
    let text = mixed_panels();
    assert!(
        text.contains(&format!("{A}\n\nHousehold finances\n\n{B}\n\n{C}")),
        "{text}"
    );
    assert!(!text.contains(HIDDEN));
}

#[test]
fn topic_directory_is_not_an_article_panel() {
    let text = mixed_panels();
    assert!(
        text.contains("new road") && !text.contains("Latest News"),
        "{text}"
    );
}
