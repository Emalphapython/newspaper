use emalpha_newspaper::parse;
const FACT: &str =
    "The new rail bridge opens in January after three years of construction on the river.";
const BODY:&str="The local council has spent more than thirty million dollars on this line over the last year alone.";
fn check(deck: &str, desc: &str) {
    let html=format!("<meta property='og:description' content='{desc}'><main class='listicle-container'><header><h1>The new rail line</h1>{deck}</header><article><p>{BODY}</p><p>The mayor also announced an investment in rail freight terminals in the north of the city.</p></article></main>");
    let t = parse(&html, "en").text;
    assert!(t.starts_with(FACT) && t.contains(BODY), "{t}");
    assert_eq!(t.matches(FACT).count(), 1);
    for bad in [
        format!("<aside>{deck}</aside>"),
        format!("<div hidden>{deck}</div>"),
    ] {
        assert!(!parse(&html.replace(deck, &bad), "en").text.contains(FACT));
    }
}
#[test]
fn prefix_lead() {
    check(
        &format!("<div class='post-lead' itemprop='description'>{FACT}</div>"),
        FACT.split_once(" on the").unwrap().0,
    );
}
#[test]
fn exact_lead() {
    check(&format!("<p class='post-detail-sapo'>{FACT}</p>"), FACT);
}
#[test]
fn intro() {
    check(
        &format!("<div class='listicle-intro'><p>{FACT}</p></div>"),
        "Short summary",
    );
}
#[test]
fn caption() {
    check(&format!("<div><div class='picture'><img alt='{FACT}'></div><div class='picture-title'>{FACT}</div></div>"),"Short summary");
}
