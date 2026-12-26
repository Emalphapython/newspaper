use emalpha_newspaper::parse;

const LEAD: &str =
    "Government ministers have announced a new funding plan for schools across the region.";
fn article(first: &str, second: &str, extra: &str) -> String {
    parse(&format!("<article><p class='{first}'>{LEAD}</p><p class='{second}'>{LEAD}{extra}</p><p>The money will be distributed in two stages over the course of the next three years.</p></article>"),"").text
}
#[test]
fn responsive_leads_appear_once() {
    for (a, b) in [
        ("hidden tablet-lg:block", "tablet-lg:hidden"),
        ("sm:hidden", "hidden sm:block"),
    ] {
        let text = article(a, b, "");
        assert_eq!(text.matches(LEAD).count(), 1, "{text}");
        assert!(text.contains("distributed"));
    }
}
#[test]
fn keep_editorial_repetition() {
    for (a, b, extra) in [
        ("", "", ""),
        ("hidden sm:block", "lg:hidden", ""),
        (
            "hidden sm:block",
            "sm:hidden",
            " This follows weeks of negotiation.",
        ),
    ] {
        let text = article(a, b, extra);
        assert_eq!(text.matches(LEAD).count(), 2, "{text}");
        assert!(text.contains(extra));
    }
}
