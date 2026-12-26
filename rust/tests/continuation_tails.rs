use emalpha_newspaper::parse;

#[test]
fn continuation_stops_at_paired_promotional_signals() {
    let a = "The council approved its new transportation plan at a meeting on Tuesday.";
    let b = "The first section of road will take more than a year to complete.";
    let c = "The rest of the project will depend on the funding available next year.";
    for tail in [
        "<h2>What To Read Next</h2><ul><li><p><a href='/'>Tips</a> for readers who would like to save more of their income every month.</p></li></ul>",
        "<h2><em>A guide for new investors</em></h2><p><em>(Sponsor)</em> Get this new report today.</p><p><a href='/'>Learn more</a> about this new opportunity and sign up for the report.</p>",
        "<p><em>This article is general in nature and does not constitute investment advice.</em></p><p><strong>Have feedback on this article?</strong> <a href='/'>Get in touch</a> with our editors today.</p>",
        "<p>Want the latest recommendations from our team? <a href='/'>Download the free report</a></p>",
        "<h2>Should you invest in shares right now?</h2><p>Our newsletter has a new list of recommendations.</p><p><a href='/'>See the list</a></p><hr><p><em>Disclosure</em></p><p>More reading</p><ul><li><a href='/'>Tips</a></li></ul><p>Publisher 2026</p>",
        "<p><h2>Should you invest in shares right now?</h2><p>Our newsletter has a new list of recommendations.</p><a href='/'><p>See the list</p></a></p><hr><p>More reading</p><ul><li><a href='/'>Tips</a></li></ul>",
        "<h2>What stock do we like better right now?</h2><p>Our analysts have prepared a stock report for you.</p><p>It is available free of charge.</p><p><a href='/'>Get your copy</a></p><hr><p>More reading</p><ul><li><a href='/'>Tips</a></li></ul>",
    ] {
        let html = format!(r#"<article><div data-testid="article-body"><div><p>{a}</p></div>
            <div><button aria-label="Story Continues">Show more</button></div>
            <div class="read-more-wrapper" style="display:none"><p>{b}</p><p>{c}</p>{tail}</div>
            </div></article>"#);
        assert_eq!(parse(&html, "en").text, format!("{a}\n\n{b}\n\n{c}"), "{tail}");
        let resumed = html.replace(&format!("<p>{c}</p>{tail}"), &format!("{tail}<p>{c}</p>"));
        assert!(parse(&resumed, "en").text.ends_with(c), "{tail}");
        if tail.contains("right now?") {
            let unpaired = html.replace("<hr>", "");
            assert!(parse(&unpaired, "en").text.contains("right now?"));
        }
    }
}
