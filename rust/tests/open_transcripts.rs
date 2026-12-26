use emalpha_newspaper::parse;
const TITLE: &str = "Economic outlook for the coming year";
const LEAD: &str =
    "Economists anticipate a slowdown in the coming year after a long period of growth.";
const BODY: &str =
    "The central bank has published its latest projections for the coming year today.";
#[test]
fn transcript_toggle_requires_reciprocal_ids_and_title() {
    let html = format!(
        r#"<title>{TITLE}</title><article><p>{LEAD}</p><h3><button id="control" aria-expanded="false" aria-controls="panel">Full transcript of {TITLE}</button></h3><section aria-hidden="true" aria-labelledby="control" id="panel">{}</section></article>"#,
        format!("<p>{BODY}</p>").repeat(4)
    );
    assert!(parse(&html, "en").text.contains(BODY));
    for bad in [
        html.replace("Full transcript of", "More about"),
        html.replace("id=\"panel\"", "id=\"other\""),
        html.replace("<article>", "<article data-access='paid'>"),
        html.replace("<section ", "<section hidden "),
        html.replace("<button ", "<button style='display:none' "),
        html.replace("<h3>", "<h3 style='display:none'>"),
        html.replace("<section ", "<div style='display:none'><section ")
            .replace("</section>", "</section></div>"),
    ] {
        assert!(!parse(&bad, "en").text.contains(BODY));
    }
}
#[test]
fn timed_video_transcript() {
    let rows = (0..4)
        .map(|i| format!("<div><span>00:0{i}</span><p>{BODY}</p></div>"))
        .collect::<String>();
    let html = format!(
        r#"<title>{TITLE}</title><main><p>{LEAD}</p><div class="video-container"><aside><div class="transcription-content">{rows}</div></aside><button aria-expanded="false" aria-controls="transcription-content">Transcripción</button></div></main>"#
    );
    assert!(parse(&html, "en").text.contains("00:03 The central"));
    assert!(!parse(&html.replace("00:03", "x"), "en")
        .text
        .contains("00:02 The central"));
}
#[test]
fn visible_editorial_summary() {
    let html = format!(
        r#"<meta property="og:description" content="Brief: {LEAD}"><div class="article-detail"><div><div><div class="story_shortdescription"><p>New research. {LEAD}</p></div></div></div><div class="editor"><p>{BODY}</p></div><div class="editor"><p>{BODY}</p></div><div><button>Read More</button></div></div>"#
    );
    assert!(parse(&html, "en").text.starts_with("New research."));
    assert!(!parse(
        &html.replace("<div class=\"story", "<div hidden class=\"story"),
        "en"
    )
    .text
    .contains(LEAD));
}

#[test]
fn detached_summary_needs_64_matching_characters_not_bytes() {
    for (suffix, include) in [("市場".repeat(32), true), ("市場".repeat(31) + "金", false)] {
        let page = format!(
            r#"<meta property="og:description" content="Brief-{suffix}">
            <div class="article-detail"><div><div class="story_shortdescription">Research: {suffix}</div></div>
            <div class="editor"><p>{BODY}</p><p>{LEAD}</p></div></div>"#
        );
        let text = parse(&page, "en").text;
        let story = format!("{BODY}\n\n{LEAD}");
        if include {
            assert_eq!(text, format!("Research: {suffix}\n\n{story}"));
        } else {
            assert_eq!(text, story);
        }
    }
}
