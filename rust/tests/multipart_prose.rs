use emalpha_newspaper::parse;
const A:&str="The central bank expects the economy to grow at a much faster pace than the government originally announced.";
const B:&str="The central bank has suggested that government spending would need to be revised to reflect recent events.";
#[test]
fn split_editorial_columns() {
    let column = |s| {
        format!("<div><div class='article-column'><div><div class=article-column__content><p>{s}</p><p>{s}</p></div></div></div></div>")
    };
    let html=format!("<article><div class=article__main>{}<aside>Another report</aside>{}</div><div class=article-column__content><p>More stories</p></div></article>",column(A),column(B));
    let v = parse(&html, "en").text;
    assert!(
        v.contains(A) && v.contains(B) && !v.contains("More stories"),
        "{v}"
    );
}
#[test]
fn sections_in_scrolling_story() {
    let part = |s| {
        format!("<section class='content-slice scroll-section'><div><div><p>{s}</p><p>{s}</p><p>{s}</p></div></div></section>")
    };
    let html = format!(
        "<main><div class=slice-wrapper>{}</div><div hidden>{}</div><div class=slice-wrapper>{}</div></main>",
        part(A),
        part("Hidden statement"),
        part(B)
    );
    let v = parse(&html, "en").text;
    assert!(
        v.contains(A) && v.contains(B) && !v.contains("Hidden"),
        "{v}"
    );
}
#[test]
fn executive_summary_preceding_analysis() {
    let html=format!("<article><div><div><h2>Executive summary</h2><div><p>{A}</p><p>{A}</p><p>{A}</p></div></div><div class=prose-analysis>{}</div></div></article>",format!("<p>{B}</p>").repeat(8));
    let v = parse(&html, "en").text;
    assert!(v.contains(A) && v.contains(B), "{v}");
}
#[test]
fn article_preview_slot_only() {
    let html=format!("<meta property='og:title' content='The new plan for the city'><article-view title='The new plan for the city' :is-teaser-reading='true'><template v-slot:article-text='slotProps'><p>{A}</p><p>{B}</p><end-preview-card>Register now</end-preview-card></template><template v-slot:credits><p>Credits</p></template></article-view>");
    let v = parse(&html, "en").text;
    assert_eq!(v, format!("{A}\n\n{B}"));
    assert!(parse(&html.replace("title='The", "title='Other"), "en")
        .text
        .is_empty());
}
