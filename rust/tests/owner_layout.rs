use emalpha_newspaper::parse;

const REPORT: &str = "Local authorities announced a reduction in the cost of running the public transport system this year.";
const NOTICE: &str = "This unrelated block provides information about the terms and conditions that apply to all users of this service.";

#[test]
fn popup_cannot_replace_the_report() {
    let html = format!("<div><p>{REPORT}</p></div><div data-elementor-type='popup' class='elementor elementor-location-popup'><p>{NOTICE}</p><p>{NOTICE}</p></div>");
    assert_eq!(parse(&html, "en").text, REPORT);
}

#[test]
fn copyright_section_cannot_replace_the_report() {
    let html = format!("<article><section><p>{REPORT}</p></section><section class='index_copyRight_abc'><p class='index_copyRightCh_xyz'>{NOTICE}</p><p class='index_copyRightZh_zxy'>{NOTICE}</p></section></article>");
    assert_eq!(parse(&html, "en").text, REPORT);
}

#[test]
fn content_between_ads_requires_corroboration() {
    let page = format!("<meta property='og:title' content='Transport update - New details'><meta property='og:description' content='{REPORT}'><div id='v-ad-top-bot' class='document_content'><div><h1>Transport update</h1><div class='document_summary_content'>{REPORT}</div></div></div>");
    assert_eq!(parse(&page, "en").text, REPORT);
    for hidden in [
        page.replace("og:description", "other"),
        page.replace("<div id=", "<div hidden id="),
        page.replace("<h1>Transport update", "<h1>Something else"),
    ] {
        assert!(!parse(&hidden, "en").text.contains(REPORT));
    }
}
