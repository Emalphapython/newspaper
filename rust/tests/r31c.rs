use emalpha_newspaper::parse;

const LEAD: &str =
    "The regional survey recorded the following prices at independent suppliers on Tuesday.";
const END: &str =
    "The figures will be updated after the committee meets again at the end of the month.";

#[test]
fn short_blocks_stay_in_order_without_choosing_the_story() {
    for (lang, rows) in [
        ("en", ["Copper 43.70", "Zinc 18.25"]),
        ("es", ["Compra 19,40", "Venta 19,91"]),
        ("ja", ["東京 ３５円", "京都 ２８円"]),
        ("ko", ["서울 150원", "부산 127원"]),
        ("ur", ["کراچی ۴۵", "لاہور ۶۰"]),
        ("fr", ["En hausse", "En baisse"]),
    ] {
        for wrap in ["div", "p", "li"] {
            let content = rows.map(|row| format!("<{wrap}>{row}</{wrap}>")).join("");
            let html = format!(
                "<article><p>{LEAD}</p>{content}<p>{END}</p></article><aside>Outside 9.11</aside>"
            );
            let body = parse(&html, lang).text;
            assert_eq!(
                body.split_whitespace().collect::<Vec<_>>(),
                format!("{LEAD} {} {} {END}", rows[0], rows[1])
                    .split_whitespace()
                    .collect::<Vec<_>>(),
                "{lang} {wrap} {body}"
            );
        }
    }
}
#[test]
fn inline_cells_and_boundaries() {
    let page = format!(
        r#"<article><p>{LEAD}</p>
    <div><span>North</span> <strong>120.50</strong></div>
    <div hidden>Invisible 59</div>
    <div><span>South</span> <b>115.25</b></div>
    <aside><div>Outside 44</div></aside><nav><div>Menu 8</div></nav>
    <div class="sidebar"><div>Other 77</div></div>
    <div><a href="/unrelated">Link 12</a></div>
    <p>{END}</p></article><div>Unrelated 51</div>"#
    );
    let text = parse(&page, "en").text;
    assert_eq!(
        text,
        format!("{LEAD}\n\nNorth 120.50\n\nSouth 115.25\n\n{END}")
    );
    assert!(parse(
        "<article><div>North 123</div><div>South 127</div></article>",
        "en"
    )
    .text
    .is_empty());
}

#[test]
fn retry_only_on_a_complete_non_story() {
    for (lang, prompt) in [
        ("es","Cargando..."),
        ("en","Loading…"),
        ("pt","Carregando..."),
        ("es","Redacción: Ana Morales 28 NOV 2026 | 11:19 H"),
        ("en","This question is for testing whether you are a human visitor and to prevent automated spam submission.<br>Audio is not supported in your browser.<br>What code is in the image?<br>Your support ID is: 123456."),
    ] {
        let html=format!("<article><p>{prompt}</p></article>");
        assert!(parse(&html,lang).text.is_empty(),"{prompt}");
        let full=format!("<article><p>{prompt}</p><p>{LEAD}</p></article>");
        assert!(parse(&full,lang).text.contains(LEAD),"{prompt}");
    }
}

#[test]
fn short_alerts_and_quoted_controls_survive() {
    for text in ["Loading costs fell 5%.","Cargando... se lee en las pantallas tras el fallo del banco.","Redacción: Ana Morales 28 NOV 2026 | 11:19 H. El peso cayó 2%.","This question is for testing whether you are a human visitor and to prevent automated spam submission. The court ordered the bank to remove it.","Rates fell 5%."] {
        assert!(parse(&format!("<article><p>{text}</p></article>"),"en").text.contains(text),"{text}");
    }
}

#[test]
fn retain_closing_rows_without_crossing_a_section_break() {
    let rows: Vec<_> = (1..=7).map(|i| format!("Supplier {i} 1{i}.22")).collect();
    let markup: String = rows.iter().map(|s| format!("<div>{s}</div>")).collect();
    for (start, end) in [
        ("<article>", "</article>"),
        ("<div itemprop='articleBody'>", "</div>"),
    ] {
        let page = format!(
            "{start}<p>{LEAD}</p>{markup}<hr><div>More 19.00</div><div>Other 33.10</div>{end}"
        );
        assert_eq!(
            parse(&page, "en").text,
            format!("{LEAD}\n\n{}", rows.join("\n\n"))
        );
    }
}
