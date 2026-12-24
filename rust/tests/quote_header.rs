use emalpha_newspaper::parse_with_url;

const URL: &str = "https://example.org/quote/AC.F/seasonality";
const PAGE: &str = r#"<title>Acme Holdings (AC.F) Seasonal Returns Chart</title>
<main><header data-testid="quote-hdr">
<span class="exchange">Berlin <span aria-hidden="true">•</span> EUR</span>
<h1>Acme Holdings (AC.F)</h1>
<section data-testid="quote-price">
<section class="primary" data-testid="price-statistic">
<span data-testid="qsp-price"><number-flow-svelte><template>888</template><span hidden>999</span><span>16.70</span></number-flow-svelte></span>
<span data-testid="qsp-price-change">+0.30</span>
<span data-testid="qsp-price-change-percent">(+1.83%)</span>
<span class="marketTimeNotice">At close December 18</span></section>
<section><span data-testid="qsp-price">765</span></section></section></header>
<section><p>Historical seasonality and average monthly price returns for the years from 2016 to 2026.</p></section></main>"#;

#[test]
fn keeps_only_the_matching_market_snapshot() {
    let text = parse_with_url(PAGE, URL, "en").text;
    assert!(text.contains("Berlin EUR 16.70 +0.30 (+1.83%)"), "{text}");
    assert!(text.contains("Historical seasonality"));
    assert!(!text.contains("888") && !text.contains("999") && !text.contains("765"));
}

#[test]
fn ignores_ambiguous_or_hidden_market_snapshot() {
    for page in [
        PAGE.replace("class=\"primary\"", "hidden class=\"primary\""),
        PAGE.replace("<h1>Acme", "<h1>Other"),
        PAGE.replace(
            "<number-flow-svelte>",
            "<number-flow-svelte data-symbol='OTHER'>",
        ),
    ] {
        assert!(!parse_with_url(&page, URL, "en").text.contains("16.70"));
    }
}

#[test]
fn rejects_conflicting_symbols_and_restricted_quote_wrappers() {
    for target in ["quote-hdr", "quote-price", "price-statistic", "qsp-price"] {
        let attr = format!("data-testid=\"{target}\"");
        for marker in [
            "data-symbol='OTHER'",
            "id='subscriber-only'",
            "id='premium'",
            "id='paywall'",
            "inert",
        ] {
            let page = PAGE.replace(&attr, &format!("{attr} {marker}"));
            let text = parse_with_url(&page, URL, "en").text;
            assert!(!text.contains("16.70"), "{target} {marker}: {text}");
            assert!(text.contains("Historical seasonality"));
        }
    }
}
