use emalpha_newspaper::parse;

const FIRST: &str =
    "The committee has published its annual report on the state of international trade.";
const LAST: &str = "The researchers expect the market to continue growing over the next decade.";

fn check(block: &str, fact: &str) {
    let page = format!(
        "<article><div class='entry-content'><p>{FIRST}</p>{block}<p>{LAST}</p></div></article>"
    );
    let body = parse(&page, "en").text;
    assert_eq!(body.matches(fact).count(), 1, "{body}");
    assert!(
        body.find(FIRST).unwrap() < body.find(fact).unwrap()
            && body.find(fact).unwrap() < body.find(LAST).unwrap()
    );
    assert!(!body.contains("display:grid"));
    assert!(!parse(
        &page.replace(block, &format!("<div hidden>{block}</div>")),
        "en"
    )
    .text
    .contains(fact));
}

#[test]
fn labelled_plot() {
    check("<figure aria-label='Market share'><style>.plot{display:grid}</style><h3>Import share by volume</h3><p class='unit'>Percentage</p><div class='legend'>Imports</div><div class='plot'><span class='point'>74%</span><span class='point'>69%</span></div><div class='labels'>2023 2024</div><figcaption>Source: European Commission</figcaption></figure>", "74% 69%");
}
#[test]
fn styled_table() {
    check("<figure><style>table{display:grid}</style><table><tr><th>Company</th><th>Rate</th></tr><tr><td>Industrial Metals</td><td>75,3%</td></tr></table><figcaption>Source: European Commission</figcaption></figure>", "Industrial Metals 75,3%");
}
#[test]
fn labelled_svg() {
    check("<figure><svg role='img' aria-label='Daily trend'><g><text>3500</text><text>3750</text><text>High 3726.492</text><text>Low 3652.508</text></g></svg></figure>", "High 3726.492");
}
#[test]
fn percentage_callout() {
    check("<p>.</p><div class='td-paragraph-padding-6'><h3><span>Exports represented 0,8% of the national total for this period.</span></h3></div>", "0,8%");
}
#[test]
fn confirmed_caption() {
    let page=format!("<article><div><h1>Trade report</h1><p>{FIRST}</p></div><div><div><img data-caption='Storage facilities at the port of entry.'></div><div><p>Storage facilities at the port of entry.</p></div></div><div class='prose'><p>{LAST}</p></div></article>");
    let body = parse(&page, "en").text;
    assert_eq!(body.matches("Storage facilities").count(), 1, "{body}");
}

fn reject(block: &str, unwanted: &str) {
    let page = format!(
        "<article><div class='entry-content'><p>{FIRST}</p>{block}<p>{LAST}</p></div></article>"
    );
    let body = parse(&page, "en").text;
    assert!(body.contains(FIRST) && body.contains(LAST), "{body}");
    assert!(!body.contains(unwanted), "{body}");
}

#[test]
fn linked_discount_is_not_a_report_statistic() {
    reject("<div class='td-paragraph-padding-6'><h3><a href='/sale'>Buy our premium plan today for 50% off this month only!</a></h3></div>", "50%");
}

#[test]
fn calendar_ticks_are_not_prices() {
    reject("<figure><svg role='img' aria-label='Daily trend'><g><text>Jan 2025</text><text>Feb 2025</text><text>Mar 2025</text></g></svg></figure>", "2025");
}

#[test]
fn sponsored_figures_and_callouts_stay_out() {
    reject("<div class='sponsored-content'><p>The committee has published its annual report on the state of international trade.</p><figure><svg role='img' aria-label='Daily trend'><text>High 3726.492</text><text>Low 3652.508</text></svg></figure></div>", "3726.492");
    reject("<div class='td-paragraph-padding-6 sponsored'><h3>Exports represented 0,8% of the national total for this period.</h3></div>", "0,8%");
}

#[test]
fn chart_values_follow_selected_heading() {
    let chart="<figure class='report-data-chart'><div>Changes in the service sector across Europe</div><div>Annual change compared with last year</div><div style='display:flex'><div><div>Manufacturing</div><div><span>+3,2%</span></div></div><div><div>Transport</div><div><span>-1,1%</span></div></div></div><figcaption>Source: National Office for Economic Statistics.</figcaption></figure>";
    check(chart, "Manufacturing +3,2%\nTransport -1,1%");
    reject(
        &format!("<div class='sponsored'>{chart}</div>"),
        "Manufacturing +3,2%",
    );
}

#[test]
fn static_financing_example_keeps_inputs_and_total() {
    let example="<div><div><label>Price</label><strong>$500000</strong></div><div><label>Deposit</label><strong>20%</strong></div><p>Total payment for the entire period including the deposit</p><h1><strong>$876543</strong></h1><div><div>Interest</div><div>Capital</div></div><p>This estimate excludes taxes and other administrative expenses.</p></div>";
    check(example, "$876543");
    check(example, "Price $500000");
    reject(
        &example.replace("<strong>$876543", "<strong hidden>$876543"),
        "$876543",
    );
}
