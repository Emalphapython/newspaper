use emalpha_newspaper::parse;

const INTRO: &str = "The investment committee published its review of activity across the markets.";
const END: &str = "The institute expects this trend to continue throughout the coming year.";

fn summary(attributes: &str) -> String {
    parse(
        &format!(
            r#"<article><div class="field-item"><div><p>{INTRO}</p>
        <div {attributes} style="border:1px solid">
            <div style="display:flex"><span>Revenue</span><span>131.50</span></div>
            <div style="display:flex"><span>Costs</span><span>47.87</span></div>
            <div style="display:flex"><span>Profit</span><span>83.63</span></div>
        </div><p>{END}</p></div></div></article>"#
        ),
        "en",
    )
    .text
}

#[test]
fn restores_financial_rows_in_order_between_selected_paragraphs() {
    assert_eq!(
        summary(""),
        format!("{INTRO}\n\nRevenue 131.50\nCosts 47.87\nProfit 83.63\n\n{END}")
    );
}

#[test]
fn excludes_supplemental_panels_even_when_adjacent_to_selected_prose() {
    for class in ["sponsored", "article-sidebar", "related"] {
        assert_eq!(
            summary(&format!(r#"class="{class}""#)),
            format!("{INTRO}\n\n{END}")
        );
    }
}

#[test]
fn excludes_paid_and_advertising_panels() {
    for attributes in [r#"class="paid-content""#, r#"data-ad-slot="banner""#] {
        assert_eq!(summary(attributes), format!("{INTRO}\n\n{END}"));
    }
}

#[test]
fn stock_ranges_follow_the_quote_and_match_the_selected_company() {
    let html = r#"<section><h1>Acme Steel Share Price Live Today</h1>
        <div><div class="stock_prices"><span>Open Price</span><span>22.32</span></div>
        <div class="scalewrp">Day Range 21.00 22.32</div>
        <div class="scalewrp">52 Weeks Range 18.00 32.00</div></div></section>
        <article><p>Acme Steel has fallen below its previous close price during the past day of trading.</p>
        <p>The institute expects this trend to continue throughout the coming year.</p></article>"#;
    assert!(parse(html, "en").text.starts_with(
        "Open Price 22.32 Day Range 21.00 22.32 52 Weeks Range 18.00 32.00\n\nAcme Steel"
    ));
    for changed in [
        html.replacen("Acme Steel", "Other Steel", 1),
        html.replace(
            "52 Weeks Range",
            r#"<span data-ad-slot="banner"></span>52 Weeks Range"#,
        ),
    ] {
        assert!(!parse(&changed, "en").text.contains("Open Price"));
    }
}

#[test]
fn quote_uses_full_amount_once_and_ignores_animated_digits() {
    let html = r#"<main><section data-testid="quote-hdr"><h1>Acme Steel (ACME)</h1>
      <span data-testid="qsp-price"><number-flow-svelte><template>1 2 3</template><span>47.89</span></number-flow-svelte></span>
      <span data-testid="qsp-price-change"><number-flow-svelte><span>+0.33</span></number-flow-svelte></span>
      <span data-testid="qsp-price-change-percent"><number-flow-svelte><span>(+0.69%)</span></number-flow-svelte></span>
      <span class="marketTimeNotice">Close 16:00</span></section>
      <article><p>Acme Steel produces materials for construction and transportation around the world.</p>
      <p>The institute expects this trend to continue throughout the coming year.</p></article></main>"#;
    let text = parse(html, "en").text;
    assert!(
        text.starts_with("Acme Steel (ACME) 47.89 +0.33 (+0.69%)\nClose 16:00\n\nAcme Steel"),
        "{text}"
    );
    assert_eq!(text.matches("47.89").count(), 1);
    assert!(!text.contains("1 2 3"));
    let paid = html.replace("<section ", r#"<section class="paid-content" "#);
    assert!(!parse(&paid, "en").text.contains("47.89"));
}

#[test]
fn selected_heading_anchors_quote_and_corroborated_chart_timestamp() {
    for (block, expected) in [
        (
            r#"<div class="asset-outlook-inline"><div class="outlook-box-header"><div class="asset-name">Acme Steel <span class="asset-shortname">ACME</span></div><div class="box-price-value">$92,36</div></div><div class="outlook-row">XXX</div></div>"#,
            "Acme Steel ACME $92,36",
        ),
        (
            r#"<figure><svg role="img" aria-label="Acme Steel order book"><text>Snapshot: 2026-12-04 07:10 Interval: 50</text></svg><figcaption>Source: Exchange (2026-12-04 07:10)</figcaption></figure>"#,
            "Snapshot: 2026-12-04 07:10 Interval: 50",
        ),
    ] {
        let html = format!(
            r#"<article><div class="blogContent"><p>{INTRO}</p><h3>The Acme Steel order book</h3>{block}<p>{END}</p></div></article>"#
        );
        let result = parse(&html, "en").text;
        assert_eq!(
            result,
            format!("{INTRO}\n\nThe Acme Steel order book\n\n{expected}\n\n{END}")
        );
        assert!(!parse(
            &html.replace("blogContent", "blogContent paid-content"),
            "en"
        )
        .text
        .contains(expected));
    }
}
