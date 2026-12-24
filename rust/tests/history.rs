use emalpha_newspaper::parse;
#[test]
fn dated_rows_survive_within_an_article() {
    let row = |date: &str, price: &str| {
        format!("<div role='row'><span role='cell'><time datetime='{date}'>{date}</time></span> <span role='cell'>{price}</span></div>")
    };
    let start =
        "The latest device has a lower price than it did when the company released it this year.";
    let end = "The price is expected to rise in the next month as demand for the device grows.";
    let rows = format!(
        "{}{}<div hidden>{}</div>",
        row("2026-03-11", "$13.55"),
        row("2026-01-12", "previous retail price $100.05"),
        row("2026-03-04", "$17.88")
    );
    let html=format!("<article><div><p>{start}</p><section><div role='table'><div role='rowgroup'>{rows}</div></div></section><p>{end}</p></div></article>");
    let text = parse(&html, "en").text;
    assert!(text.contains("$13.55"), "{text}");
    assert!(text.contains("$100.05"));
    assert!(!text.contains("$17.88"));
    assert!(
        !parse(&html.replace("role='table'", "role='presentation'"), "en")
            .text
            .contains("$13.55")
    );
}
