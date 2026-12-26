use emalpha_newspaper::parse;
#[test]
fn article_atoms_exclude_cards_between_text_blocks() {
    let first = "The city council has agreed to open the new park to the public this summer after a long debate.";
    let last = "The park will have a new playground and a footpath to the town centre when it opens in July.";
    let atom = |kind: &str, text: &str| {
        format!("<div class='i-atom i-atom-{kind}'><div class='container'><div class='i-rich-text'><p>{text}</p></div></div></div>")
    };
    let page = format!(
        "<section class='r-i-articles-content__atoms'>{}{}{}{}</section>",
        atom("text", first),
        atom("article", "Read also the latest news from this city."),
        atom("text", last),
        atom("text", "Hidden.").replace("<p>", "<p hidden>")
    );
    assert_eq!(parse(&page, "en").text, format!("{first}\n\n{last}"));
}
