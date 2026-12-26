use emalpha_newspaper::parse;

#[test]
fn visible_figure_captions_support_story_prose() {
    let start = "The committee met to discuss the report on the flooding in town.";
    let caption = "The river reached its highest level in 20 years on Monday.";
    let end = "The board plans to release the full report on Tuesday.";
    for media in [
        format!("<figure><img><figcaption class='wp-element-caption'>{caption}</figcaption></figure>"),
        format!("<figure class='image-with-caption'><img><figcaption><span class='media__caption'>{caption}</span></figcaption></figure>"),
        format!("<figure><img><figcaption class='caption-bottom'><p>{caption}</p></figcaption></figure>"),
        format!("<div><img><div class='blank-caption'>{caption}</div></div>"),
        format!("<div class='picture'><div><div><div class='description'>{caption}</div></div></div></div>"),
    ] {
        let html = format!("<article><p>{start}</p>{media}<figure hidden><figcaption>The river was diverted by the new upstream weir last year.</figcaption></figure><figure><figcaption class='caption related'>The old related story mentions another flood in town.</figcaption></figure><p>{end}</p></article><article>{media}</article>");
        assert_eq!(parse(&html,"en").text,format!("{start}\n\n{caption}\n\n{end}"));
        assert!(parse(&format!("<article>{media}</article>"),"en").text.is_empty());
    }
}

#[test]
fn labelled_chart_rows_support_adjacent_prose() {
    let intro = "The bank published its revised estimates for exports on Thursday.";
    let end = "The revised estimates assume a gradual improvement in demand.";
    let chart="<figure><figcaption>Exports relative to GDP</figcaption><div><div><span>Malaysia</span> <span>47.2%</span></div></div><div hidden><span>Draft</span> <span>34.7%</span></div><div><a href='/'>See also 2022</a></div></figure>";
    let body = parse(
        &format!("<article><p>{intro}</p>{chart}<p>{end}</p></article>"),
        "en",
    )
    .text;
    assert!(
        body.contains("Exports relative to GDP") && body.contains("Malaysia 47.2%"),
        "{body}"
    );
    assert!(!body.contains("Draft") && !body.contains("See also"));
    assert!(parse(chart, "en").text.is_empty());
}
#[test]
fn unfiltered_gallery_prose_remains_a_story() {
    let sentence = "The singer worked as a teacher for ten years before releasing her first album.";
    let gallery=format!("<article><figure><figcaption><span class='cutline-text'><p>{sentence}</p></span></figcaption></figure></article>");
    assert_eq!(parse(&gallery, "en").text, sentence);
}
#[test]
fn adjacent_chart_spans_keep_their_boundaries() {
    let html="<article><p>The committee will issue new forecasts for growth later in the year.</p><figure><figcaption>Economic forecasts</figcaption><div><span>October</span><span>15%</span></div></figure><p>The revised estimates assume a gradual improvement in demand.</p></article>";
    assert!(parse(html, "en").text.contains("October 15%"));
}

#[test]
fn chart_units_and_bold_values_remain_distinct_from_years() {
    let html = "<article><p>The bank published its revised estimates for exports on Thursday.</p>
        <figure><strong>Debt instruments</strong><small>Saldo transakcji za 12 miesięcy, mld zł</small></p>
        <div><div><span>XI 2024–X 2025</span><b>0,9</b></div></div>
        <div><div><span>XI 2025–X 2026</span><b>26,3</b></div></div>
        <figcaption>Source: NBP</figcaption></figure>
        <p>The revised estimates assume a gradual improvement in demand.</p></article>";
    let body = parse(html, "en").text;
    assert!(
        body.contains("Debt instruments\n\nSaldo transakcji za 12 miesięcy, mld zł\n\nXI 2024–X 2025 0,9\n\nXI 2025–X 2026 26,3"),
        "{body}"
    );
}
