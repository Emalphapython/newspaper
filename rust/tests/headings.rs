use emalpha_newspaper::parse;

#[test]
fn nested_articles_with_their_own_headings_stay_separate() {
    let story = "The library will offer classes in the summer to children of all ages.";
    let related = "The local baseball team won its first game of the season last week.";
    for heading in ["<h4>Baseball</h4>", "<p>Sponsored</p><h2>Baseball</h2>"] {
        let html = format!("<meta property='og:type' content='article'><article><h1>The library opens</h1><div><article class='copy'>{}</article><article class='copy'>{heading}<p>{related}</p><p>{related}</p></article></div></article>",format!("<p>{story}</p>").repeat(4));
        assert_eq!(parse(&html, "en").text, [story; 4].join("\n\n"));
    }
}
