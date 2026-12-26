use emalpha_newspaper::parse;
#[test]
fn nested_article_sections_share_a_body() {
    let lead = "Local officials have released a report about the new railway station.";
    let second = "The work on the new station is expected to be completed next year.";
    let third = "There are more than ten people on the planning committee for the project.";
    let extra = "Another city has opened a hospital in the middle of a quiet residential area.";
    let s = format!(
        r#"<article><div class="ArticleBody"><article class="articlecontent"><p>{lead}</p></article><article class="articlecontent"><p>{second}</p></article><article class="articlecontent"><p>{third}</p></article><article><p>{extra}</p></article></div></article>"#
    );
    assert_eq!(
        parse(&s, "en").text,
        format!("{lead}\n\n{second}\n\n{third}")
    );
}
