use emalpha_newspaper::parse;
const LEAD:&str="The research team has published its second annual report on the changes in manufacturing costs across the country.";
const END:&str="The newly announced measures will take effect in the spring after the government reviews the report in full.";
#[test]
fn attached_credits_follow_their_own_paragraph() {
    let h = format!(
        r#"<article><p>{LEAD}</p><p>Wire | <a href="https://wire.test/a">Read the original article</a></p><p>{END}</p><p>Zdroj: <a href="https://wire.test/b">wire.cz</a></p></article>"#
    );
    let t = parse(&h, "en").text;
    assert!(
        t.contains(&format!(
            "{LEAD}\n\nWire | Read the original article\n\n{END}\n\nZdroj: wire.cz"
        )),
        "{t}"
    );
}
#[test]
fn credited_figure_belongs_to_selected_prose() {
    let h = format!(
        r#"<article><figure><img src="a.jpg"><figcaption>(사진=연구소)</figcaption></figure><p>{LEAD}</p><p>{END}</p><p hidden>（文章来源：广告）</p></article>"#
    );
    let t = parse(&h, "en").text;
    assert!(t.contains(&format!("(사진=연구소)\n\n{LEAD}")), "{t}");
    assert!(!t.contains("广告"));
}
#[test]
fn prose_introduced_list_keeps_its_partially_linked_first_reason() {
    let h = format!(
        r#"<article><p>{LEAD}</p><p>The manufacturers have become increasingly competitive across a range of products, helped by:</p><ul><li>long-term <a href="https://source.test">industrial policies</a></li><li>government support for technological development</li><li>investment in integrated supply chains</li></ul><p>{END}</p></article>"#
    );
    assert!(parse(&h, "en")
        .text
        .contains("long-term industrial policies"));
}

#[test]
fn single_source_link_may_follow_an_empty_placement() {
    let block = format!(
        r#"<article><p>{LEAD}</p><p>{END}</p><div><div></div></div><p>Via: <a href="https://source.test/item">Newswire</a></p></article>"#
    );
    let text = parse(&block, "en").text;
    assert!(text.ends_with(&format!("{END}\n\nVia: Newswire")), "{text}");
    let greek = parse(&block.replace("Via:", "Πηγή:"), "en").text;
    assert_eq!(greek.matches("Πηγή: Newswire").count(), 1);
    for other in [
        block.replace("Via:", "Shop:"),
        block.replace("href=", "class='sponsored' href="),
        block.replace("href=", "rel='nofollow Sponsored' href="),
        block.replace("<p>Via:", "<p hidden>Via:"),
        block.replace("<div></div>", "<div>Other story</div>"),
    ] {
        let text = parse(&other, "en").text;
        assert!(!text.contains("Newswire"), "{text}");
    }
}

#[test]
fn recover_consecutive_citations_after_selected_conclusion() {
    let note = |i| {
        format!(
            r#"<p><small>{i}. <a href="https://source.test/{i}">Independent Agency annual report into productivity in the manufacturing industry</a> (2026).</small></p>"#
        )
    };
    let block = format!(
        "<article><p>{LEAD}</p><p>{END}</p><p><strong>Footnotes</strong></p>{}{}</article>",
        note(1),
        note(2)
    );
    let text = parse(&block, "en").text;
    assert!(
        text.contains(&format!("{END}\n\nFootnotes\n\n1. Independent Agency")),
        "{text}"
    );
    assert_eq!(text.matches("Independent Agency").count(), 2);
    for other in [
        block.replace("<small>2.", "<small hidden>2."),
        block.replace("<small>2.", "<small>4."),
    ] {
        assert!(!parse(&other, "en").text.contains("Independent Agency"));
    }
}
