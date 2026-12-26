use emalpha_newspaper::parse;
#[test]
fn repeated_nested_prose_blocks_share_a_single_story() {
    let first = "The board voted to approve the plans for the new library on Monday.";
    let last = "The library will offer classes in the summer to children of all ages.";
    for wrapped in [false, true] {
        let block = |s: &str| {
            let article = format!("<article class='copy'><p>{s}</p><p>{s}</p></article>");
            if wrapped {
                format!("<div class='segment'>{article}</div>")
            } else {
                article
            }
        };
        let html = format!("<meta property='og:type' content='article'><article><h1>The library opens</h1><div>{}{}<article class='copy'><h2>Sports news</h2><p>{first}</p><p>{last}</p></article></div></article>",block(first),block(last));
        assert_eq!(
            parse(&html, "en").text,
            format!("{first}\n\n{first}\n\n{last}\n\n{last}")
        );
    }
}
