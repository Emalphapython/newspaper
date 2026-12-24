use emalpha_newspaper::parse;

const LEAD: &str = "The survey of 600 mortgage professionals found that 70.6% expect loan volumes to rise next year. The new index opened at 72 out of 100.";

fn page() -> String {
    format!(
        r#"<div id="news-snap" aria-hidden="true" style="position:absolute;top:0;left:0;right:0;min-height:100vh;z-index:60"><article><header><h1>Mortgage professionals expect growth</h1></header><aside><p>At a Glance</p><p class="lead">{LEAD}</p><ul><li>Growth: 70.6%</li></ul></aside></article></div><div id="root"></div>"#
    )
}

#[test]
fn prerendered_article_summary() {
    assert_eq!(parse(&page(), "en").text, LEAD);
}

#[test]
fn hidden_or_restricted_snapshots_stay_empty() {
    for html in [
        page().replace("z-index:60", "display:none"),
        page().replace("top:0", "top:-9999px"),
        page().replace("<h1>", "<h2>"),
        page().replace("<aside>", "<aside hidden>"),
        page().replace("lead", "lead paywall"),
        page().replace("<article>", "<article class='locked'>"),
        page().replace("news-snap", "related"),
        page().replace("<aside>", "<aside class='promo'>"),
        page().replace("class=\"lead", "hidden class=\"lead"),
        page().replace("<header>", "<header><h1>Other report</h1>"),
    ] {
        assert_eq!(parse(&html, "en").text, "", "{html}");
    }
}

#[test]
fn keep_new_survey_figures_without_repeating_lead_or_promotions() {
    let html = page().replace("600 mortgage", "mortgage").replace("</ul>", "<li><span><strong>Survey sample:</strong> 600 professionals</span></li><li>Career satisfaction: 80/100</li><li hidden>Hidden: 91%</li><li><a href='/deal'>Save: 40%</a></li><li class='promo'>Promotion: 25%</li><li>Subscribe now</li></ul>");
    let lead = LEAD.replace("600 mortgage", "mortgage");
    assert_eq!(
        parse(&html, "en").text,
        format!("{lead}\n\nSurvey sample: 600 professionals\n\nCareer satisfaction: 80/100")
    );
    assert_eq!(parse(&html.replace("<ul>", "<ul hidden>"), "en").text, lead);
}
