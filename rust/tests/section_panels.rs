use emalpha_newspaper::parse;
const A: &str = "Revenue rose by a similar margin to 1.11 billion dollars.";
const B: &str =
    "The company will adopt the new code from the beginning of the next financial year.";

fn check(first: &str, second: &str, outer: &str) {
    let p = |t: &str| {
        format!("<p>{t}</p><p hidden>Hidden preview with more information about the new financial year.</p>")
    };
    let html = outer
        .replace("FIRST", &first.replace("TEXT", &p(A)))
        .replace("SECOND", &second.replace("TEXT", &p(B)));
    let body = parse(&html, "en").text;
    assert_eq!(body, format!("{A}\n\n{B}"));
}

#[test]
fn printed_report_columns() {
    let left = r#"<div class="row"><div class="col"><div class="abt-lk"><div class="row"><div class="col">TEXT</div></div></div></div></div>"#;
    check(
        left,
        &left.replace("abt-lk", "abt-sec-lk"),
        r#"<div id="selectable-content"><div class="container-page"><div>FIRST SECOND</div></div></div>"#,
    )
}

#[test]
fn repeated_feature_sections() {
    let sec = r#"<section class="vf-sec"><div class="vf-wrap"><div class="vf-text is-in">TEXT</div></div></section>"#;
    check(sec, sec, "<article>FIRST SECOND</article>")
}

#[test]
fn article_widget_blocks() {
    let row = r#"<div class="text_text__abc">TEXT</div>"#;
    check(
        row,
        row,
        r#"<div class="widgets_article-widgets__abc">FIRST SECOND</div>"#,
    )
}

#[test]
fn content_around_recommendations() {
    let row = r#"<div class="single-content">TEXT</div>"#;
    check(
        row,
        row,
        r#"<article>FIRST<section class="related-posts"><article><p>Another company announced that it will adopt a fully different code for its shareholders.</p></article></section> SECOND</article>"#,
    )
}

#[test]
fn preserve_caption_alongside_widget_story() {
    check(
        r#"<div class="image_image-widget__abc">TEXT</div>"#,
        r#"<div class="text_text__abc">TEXT</div>"#,
        r#"<div class="widgets_article-widgets__abc">FIRST SECOND</div>"#,
    )
}

#[test]
fn isolated_content_keeps_summary() {
    let html = format!(
        r#"<article><p class="single-lead">{B}</p><div class="single-content"><p>{A}</p><p>Investors will be able to request a copy of the annual report from the company.</p></div></article>"#
    );
    let text = parse(&html, "en").text;
    assert!(text.starts_with(B) && text.contains(A), "{text}");
}

#[test]
fn ad_split_keeps_header_summary() {
    let html = format!(
        r#"<article><header class="single-header"><p class="single-resumo">{B}</p></header><div class="single-content"><p>{A}</p></div><div class="ad-slot"></div><div class="single-content"><p>Investors will be able to request a copy of the annual report from the company.</p></div></article>"#
    );
    let text = parse(&html, "en").text;
    assert!(text.starts_with(B) && text.contains(A), "{text}");
}
