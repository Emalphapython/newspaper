use emalpha_newspaper::parse;

#[test]
fn slideshow_display_caption_supplements_prose_once() {
    let a = "The committee met to discuss the report on the flooding in town.";
    let b = "The river reached its highest level in 20 years on Monday.";
    let c = "The board plans to release the full report on Tuesday.";
    let media = format!(
        r#"<div class="article-slideshow">
        <ul><li aria-hidden="false"><div class="slide-caption">{b}</div></li>
            <li aria-hidden="true"><div class="slide-caption">An inactive slide shows an earlier report on the river.</div></li></ul>
        <div class="caption"><div class="slide-count">1 of 2</div>
            <div class="slideshow-caption">{b}</div>
            <div class="slideshow-caption" hidden>The previous slide showed the river before the flood.</div>
            <a href="/">Expand</a>
        </div></div>"#
    );
    assert_eq!(
        parse(
            &format!("<article><p>{a}</p>{media}<p>{c}</p></article>"),
            "en"
        )
        .text,
        format!("{a}\n\n{b}\n\n{c}")
    );
    assert!(parse(&media, "en").text.is_empty());
}
