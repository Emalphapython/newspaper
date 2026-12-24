use emalpha_newspaper::parse;
const START: &str = "The council released a report on the cost of food in the region today.";
const END: &str = "The new rates will take effect on the first day of the month.";
#[test]
fn short_tables_and_wrapped_labels() {
    let html=format!("<article><div><p>{START}</p><table><tr><th>Dec 31</th><td>BS</td><td>18:00</td></tr></table><table><tr><td><div>Price</div></td><td><div><div>Cost</div></div></td></tr></table><p>{END}</p></div></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{START}\n\nDec 31 BS 18:00\n\nPrice\n\nCost\n\n{END}")
    );
}
#[test]
fn sections_with_deep_prose() {
    for (tag, class) in [
        ("section", "news-content"),
        ("div", "entry-content contenido-plantilla"),
        ("div", "article__detail__body"),
    ] {
        let html=format!("<article><{tag} class='{class}'><p>{START}</p><section class=pucp-content-block><div><div><div><div><p>{END}</p></div></div></div></div></section></{tag}></article>");
        assert_eq!(
            parse(&html, "en").text,
            format!("{START}\n\n{END}"),
            "{class}"
        );
    }
}
#[test]
fn faq_cannot_replace_article() {
    let html=format!("<article><div class='article-body' data-article-body='true'><p>{START}</p></div><section><div data-faq-block='true'><details><p>{END}</p><p>{END}</p></details></div></section></article>");
    assert_eq!(parse(&html, "en").text, START);
}
#[test]
fn repeated_detail_bodies_belong_to_one_section() {
    let body = |s: &str| {
        format!("<div class=article__detail__body><div><section><p>{s}</p></section></div></div>")
    };
    let html=format!("<section class='article article__detail'>{}{}<aside><p>Extra links and more to explore.</p></aside></section><section class='article article__detail'>{}</section>",body(START),body(END),body(START));
    assert_eq!(parse(&html, "en").text, format!("{START}\n\n{END}"));
}
