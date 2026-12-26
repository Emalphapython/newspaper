use emalpha_newspaper::parse_with_url;
const URL: &str = "https://example.org/video/weather";
const PAGE: &str = r#"<meta property="og:title" content="Weather update"><meta property="og:url" content="https://example.org/video/weather/"><meta property="og:description" content="The forecaster explains why the first rain ...">
<h1>Weather update</h1>
<script type="application/ld+json">[{"@type":"VideoObject","name":"Weather update","description":"The forecaster explains why the first rain will arrive later than expected in the west of the country."}]</script>
<article><header><figure><figcaption class="figure-caption mt-1 px-1"><span>The forecaster explains why the first rain will arrive later than expected in the west of the country.</span></figcaption></figure></header></article>"#;
#[test]
fn video_caption() {
    let text = parse_with_url(PAGE, URL, "en").text;
    assert_eq!(text,"The forecaster explains why the first rain will arrive later than expected in the west of the country.");
}
#[test]
fn reject_unconfirmed_video() {
    for page in [
        PAGE.replace("<figure>", "<figure hidden>"),
        PAGE.replace("<span>", "<span aria-hidden='true'>"),
        PAGE.replace("Weather update</h1>", "Different</h1>"),
        PAGE.replace("VideoObject", "Other"),
        PAGE.replace("\"name\":", "\"isAccessibleForFree\":false,\"name\":"),
        PAGE.replace("<span>The", "<span>Another"),
        format!("<link rel='canonical' href='https://example.org/video/other'>{PAGE}"),
    ] {
        assert!(parse_with_url(&page, URL, "en").text.is_empty(), "{page}");
    }
}
#[test]
fn public_story_in_page_wide_ad_layout() {
    let page = format!("<div class='main' id='ad_portal'><article>{PAGE}</article></div>");
    assert!(parse_with_url(&page, URL, "en").text.contains("first rain"));
    assert!(
        parse_with_url(&page.replace("<div ", "<div hidden "), URL, "en")
            .text
            .is_empty()
    );
}
