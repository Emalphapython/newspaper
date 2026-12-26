use emalpha_newspaper::parse;
const A:&str="The institute published new prices across the region following the recent changes in the fuel market.";
const B:&str="The report also included the prices of several other goods in the retail sector for the month.";
fn check(panel: &str, key: &str) {
    let page =
        format!("<article><div class='entry-content'><p>{A}</p>{panel}<p>{B}</p></div></article>");
    let text = parse(&page, "en").text;
    assert_eq!(text.matches(key).count(), 1, "{text}");
    let hidden = page.replace(panel, &format!("<div hidden>{panel}</div>"));
    assert!(!parse(&hidden, "en").text.contains(key));
}
#[test]
fn flex_rows() {
    let row="<div style='display: flex; justify-content: space-between;'><span>Diesel:</span><strong>1.876 €</strong></div>";
    check(&format!("<h3>Domestic prices</h3><div style='display: grid;'><div><h4>Region One</h4>{row}{}</div></div>",row.replace("Diesel","Heating").replace("1.876","1.373")),"1.876");
}
#[test]
fn bar_pairs() {
    let row="<div>August<div style='display:flex'><div style='width:64%'></div><span>96.9</span></div></div>";
    check(&format!("<figure><strong>Market confidence</strong>{row}{}<figcaption>Source: Institute</figcaption></figure>",row.replace("August","July").replace("96.9","94.2")),"96.9");
}
#[test]
fn tile_prices() {
    let tile="<div class='tile cotizacion_value'><div class='tile is-parent'><div class='tile is-child title'>Euro purchase</div></div><div class='tile is-parent'><div class='tile is-child'><div class='topic'>Price</div><div class='value'>$1.45</div></div></div></div>";
    check(&format!("<h2>Exchange rates today</h2><div><span>Updated 12/12/2026 12:30</span></div>{tile}{}<h2>Other prices</h2>",tile.replace("purchase","sale").replace("1.45","1.57")),"$1.45");
}
#[test]
fn chart_source() {
    check("<figure class='wp-block-image'><img src='gold.png'><figcaption class='wp-element-caption'>The price of gold has fallen from 5586 USD to 3425 USD, and now stands at 3731 USD. This is a decline of 11.39 percent over the period. Source: <a href='/source'>Chart</a></figcaption></figure>","5586");
}
#[test]
fn numbered_plot() {
    let row = "<div style='display:flex'><span>FY26</span><p><span>56.41 / 67.18</span></p></div>";
    check(&format!("<div style='border:1px solid red'><div>Loans and deposits</div><div>{row}{}</div><p>Dark bars are loans, light bars are deposits.</p></div>", row.replace("FY26","FY27").replace("56.41","60.44")),"56.41");
}
#[test]
fn multi_panel_report() {
    let page=format!("<div class='field-name-body'><div class='field-item'><p>{A}</p><div><div><h1>The bank study</h1></div><h2>Costs</h2><p>{B}</p><div style='display:flex'><div>Warning 01</div><div>Funding costs could rise.</div></div><div><table><tr><td>2026</td></tr></table></div><h2>Interest</h2><div style='display:flex'><div>Warning 02</div><div>Deposit rates may change.</div></div><div><table><tr><td>2027</td></tr></table></div></div></div></div>");
    let text = parse(&page, "en").text;
    assert!(
        text.contains("Warning 01") && text.contains("Warning 02"),
        "{text}"
    );
    assert!(
        !parse(&page.replace("<div style", "<div hidden style"), "en")
            .text
            .contains("Warning 01")
    );
}
