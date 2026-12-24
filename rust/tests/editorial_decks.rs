use emalpha_newspaper::parse;

const LEAD: &str = "The debt will absorb 31.6% of national revenues if the rescue law fails.";
const BODY: &str =
    "The central bank presented its economic outlook for the new year at a meeting on Thursday.";
fn sample(deck: &str) -> String {
    format!("<meta property='og:description' content='{LEAD}'><title>Economists release forecast</title><div><header><h1>Economists release forecast</h1>{deck}</header><img><article><p>{BODY}</p><p>Several advisers outlined changes to the law that they expect to see in the next few months.</p></article></div>")
}
#[test]
fn verified_editorial_leads() {
    for deck in [
        format!("<div class='article-descr'>{LEAD}</div>"),
        format!("<div class='article-abstract'>{LEAD}</div>"),
        format!("<div class='lead'><p>{LEAD}</p></div>"),
        format!(
            "<div class='article-abstract'>{}</div>",
            LEAD.replace("law", "<a href='/source'>law</a>")
        ),
        format!("<h2 itemProp='name'>{LEAD}</h2>"),
        format!("<h2 itemprop='name'>{LEAD}</h2>"),
    ] {
        let text = parse(&sample(&deck), "en").text;
        assert!(
            text.starts_with(LEAD) && text.contains(BODY),
            "{deck} => {text}"
        );
        assert_eq!(text.matches(LEAD).count(), 1);
    }
}
#[test]
fn excludes_hidden_and_unverified_decks() {
    let deck = format!("<div class='article-descr'>{LEAD}</div>");
    for html in [
        sample(&format!("<div hidden>{deck}</div>")),
        sample(&format!(
            "<div class='article-descr'><a href='/related'>{LEAD}</a></div>"
        )),
        sample(&format!("<aside>{deck}</aside>")),
        sample(&deck).replacen(LEAD, "Other story", 1),
    ] {
        assert!(!parse(&html, "en").text.contains(LEAD));
    }
}
