use emalpha_newspaper::parse;

const OPEN: &str =
    "The cost of living rose again in the capital as the government withdrew fuel subsidies.";
const CLOSE: &str =
    "Economists said the central bank would review the figures at its next meeting in January.";

fn outline() -> String {
    let sections = (1..=12).map(|i| format!("<li><h2>{i}. Market overview</h2><p>Key facts and figures for the year</p><ol><li>Overview of the market and its size</li><li>Growth by region and by sector</li></ol></li>")).collect::<String>();
    format!("<ol class='toc-root list-unstyled'>{sections}</ol>")
}

#[test]
fn report_outline_does_not_displace_public_copy() {
    let html = format!("<div class='tab-content'>
        <div role='tabpanel' class='tab-pane active show'><h1>Inflation rises</h1><p>{OPEN}</p><aside>Buy the report</aside><p>{CLOSE}</p>
        <div class='company-panel'><p>Interactive company directory for the report.</p>
          <div class='company-toolbar'><input type='text'><select><option>Sort by rank</option></select></div>
          <div><table><tr><td>Corporate directory listings</td></tr></table></div></div></div>
        <div role='tabpanel' class='tab-pane'><div>{}</div></div></div>",outline());
    assert_eq!(parse(&html, "en").text, format!("{OPEN}\n\n{CLOSE}"));
    let static_table = html.replace("<input type='text'>", "");
    assert!(parse(&static_table, "en")
        .text
        .contains("Interactive company directory"));
}

#[test]
fn outline_alone_cannot_replace_restricted_copy() {
    let html = format!(
        "<div class='subscriber-only'><p>{OPEN}</p></div><div role='tabpanel'>{}</div>",
        outline()
    );
    assert_eq!(parse(&html, "en").text, "");
}

#[test]
fn ordinary_numbered_reporting_remains() {
    let html = format!(
        "<div role='tabpanel'>{}</div>",
        outline().replace("toc-root", "findings")
    );
    assert!(parse(&html, "en").text.contains("Growth by region"));
}
