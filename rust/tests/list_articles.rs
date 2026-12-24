use emalpha_newspaper::parse;
#[test]
fn long_prose_split_across_list_items() {
    let first = "The board voted to approve the plans for the new library on Monday, after a series of community hearings that continued throughout the summer.";
    let last = "The library will offer classes in the summer to children of all ages and plans to stay open throughout the school holidays later this year.";
    let html = format!("<meta property='og:type' content='article'><div class='article'><ul><li>{}</li><li>{}</li><li><p>The most popular stories in the world today.</p></li></ul></div>", format!("<p>{first}</p>").repeat(5), format!("<p>{last}</p>").repeat(3));
    assert_eq!(
        parse(&html, "en").text,
        [vec![first; 5], vec![last; 3]].concat().join("\n\n")
    );
}
