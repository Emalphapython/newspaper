use emalpha_newspaper::parse;

const INTRO:&str="The market has opened this morning with several changes in the prices for investors around the country.";
const END: &str =
    "The figures are based on the current conditions in the market and the announced payments.";

#[test]
fn repeated_rate_headings_label_their_values() {
    let html=format!("<article><div class='articleContent'><p>{INTRO}</p><h1>Dollar</h1><p>Buy: 53.76</p><p>Sell: 53.86</p><h1>100 Japanese yen</h1><p>Buy: 33.60</p><p>Sell: 33.80</p><p>{END}</p></div></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains("Dollar\n\nBuy: 53.76") && text.contains("100 Japanese yen\n\nBuy: 33.60"),
        "{text}"
    );
    for bad in [
        html.replace("<h1>", "<h1 hidden>"),
        html.replace("100 Japanese yen", "<a href='/quote'>100 Japanese yen</a>"),
    ] {
        assert!(!parse(&bad, "en").text.contains("100 Japanese yen"));
    }
}

#[test]
fn nested_price_comparison_keeps_labels_and_columns() {
    let html=format!("<article><div class='article-body entry-content'><p>{INTRO}</p><div><h3><strong>Price by yield</strong></h3><div><div>Stock A</div><div>Stock B</div></div><div><p><strong>Target return: </strong><strong>6%</strong></p><div><p>R$ 64,00</p></div><div><p>R$ 60,00</p></div></div><div><p><strong>Target return: </strong><strong>8%</strong></p><div><p>R$ 48,00</p></div><div><p>R$ 45,00</p></div></div><p>{END}</p></div><p>{END}</p></div></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains("Target return: 6%\n\nStock A: R$ 64,00 | Stock B: R$ 60,00")
            && text.contains("Target return: 8%\n\nStock A: R$ 48,00 | Stock B: R$ 45,00")
            && text.matches("R$ 64,00").count() == 1
            && text.matches("R$ 45,00").count() == 1,
        "{text}"
    );
    for bad in [
        html.replace("<div><p>R$", "<div hidden><p>R$"),
        html.replace("R$ 64,00", "<a href='/stock'>R$ 64,00</a>"),
    ] {
        assert!(!parse(&bad, "en").text.contains("R$ 64,00"));
    }
}
