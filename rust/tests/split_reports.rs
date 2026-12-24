use emalpha_newspaper::parse;

const INTRO: &str = "Officials outlined a broad reform of public education during a briefing in the capital on Tuesday.";
const DETAIL: &str = "The education minister confirmed that another eleven thousand teachers have completed the new training course.";
const CLOSING: &str =
    "The final decision about the national curriculum will be announced at the end of next month.";

#[test]
fn longform_interview_spans_multiple_layout_blocks() {
    let block = |s: &str| {
        format!(
            r#"<div class="container-longform"><div><div><div><p>{s}</p></div></div></div></div>"#
        )
    };
    let html = format!(
        r#"<div class="longform-blocks">{}{}{} </div><div class="related"><p>Other news</p></div>"#,
        block(INTRO),
        block(DETAIL),
        block(CLOSING)
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{INTRO}\n\n{DETAIL}\n\n{CLOSING}")
    );
}

#[test]
fn repeated_markdown_sections_with_quiz() {
    let block = |s: &str| format!(r#"<div class="md"><div class="md"><p>{s}</p></div></div>"#);
    let html = format!(
        r#"<article><div class="componentsArticleContent__text"><h2>Background</h2>{}<h2>Current results</h2>{}<form><p>Test your knowledge in the daily quiz about schools around the world.</p></form><div class="md"><div class="md"><ul><li>{CLOSING}</li><li>The department will consider the new funding request as soon as the summer session ends.</li><li>Budgeting for the next year will be discussed by the panel during the regular session.</li></ul></div></div></div></article>"#,
        block(INTRO),
        block(DETAIL)
    );
    let body = parse(&html, "en").text;
    assert!(
        body.contains(INTRO)
            && body.contains(DETAIL)
            && body.contains(CLOSING)
            && !body.contains("daily quiz"),
        "{body}"
    );
}
