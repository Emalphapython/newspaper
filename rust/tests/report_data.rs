use emalpha_newspaper::parse;
const LEAD: &str = "The report published by the institute measured changes in the past two years.";
const LAST: &str = "The committee will review its forecast again at the end of the year.";
#[test]
fn accessible_canvas_statistics() {
    let title = "The exchange rate for the dollar across the four weeks ending on the first of May";
    let page = format!(
        r#"<article><p>{LEAD}</p><div><div>{title}</div><div><canvas aria-label="{title}"></canvas></div><div class="stats-container"><div class="stat"><span>Minimum:</span><span>3.9676</span></div><div class="stat"><span>Change %:</span><span>4.6350</span></div></div></div><p>{LAST}</p></article>"#
    );
    let long = page.replace("Minimum:", "The lowest exchange rate for the period:");
    for data in [&page, &long] {
        let body = parse(data, "en").text;
        assert_eq!(body.matches("3.9676").count(), 1, "{body}");
        for variant in [
            data.replace(
                "class=\"stats-container\"",
                "inert class=\"stats-container\"",
            ),
            data.replace("<span>3.9676", "<span inert>3.9676"),
        ] {
            assert!(!parse(&variant, "en").text.contains("3.9676"));
        }
    }
    let body = parse(&page, "en").text;
    assert!(body.contains("Change %: 4.6350"), "{body}");
    assert_eq!(body.matches("3.9676").count(), 1);
    assert!(
        !parse(&page.replace("class=\"stats-container\"", "hidden"), "en")
            .text
            .contains("4.6350")
    );
}
#[test]
fn deeply_wrapped_editor_table() {
    let rows=[("Example vehicle price","Price increase"),("₹5 lakh","₹1,550"),("₹7 lakh","₹2,170")].map(|(a,b)|format!("<tr><td><div><p data-ricos-paragraph='id'>{a}</p></div></td><td><div><p data-ricos-paragraph='id'>{b}</p></div></td></tr>")).join("");
    let page=format!("<article><section data-hook='post-description'><div><p>{LEAD}</p><div data-breakout='normal'><h2>Expected impact on vehicle prices</h2></div><div type='heading'></div><div data-breakout='normal'><div><div><div><div><table data-hook='table-component'>{rows}</table></div></div></div></div></div><p>{LAST}</p></div></section></article>");
    let body = parse(&page, "en").text;
    assert_eq!(body.matches("₹1,550").count(), 1, "{body}");
    assert!(!parse(&page.replace("<table ", "<table hidden "), "en")
        .text
        .contains("₹1,550"));
}
