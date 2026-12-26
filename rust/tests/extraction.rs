use emalpha_newspaper::parse;

#[test]
fn metadata_survives_byline_cleanup_and_preserves_priority() {
    let a = parse(
        r#"<meta property="og:article:published_time" content="2024-05-10T10:00Z">
    <div class="byline"><time itemprop="datePublished" datetime="2024-05-09"></time></div>"#,
        "en",
    );
    assert_eq!(a.dates, ["2024-05-10T10:00Z", "2024-05-09"]);
}

#[test]
fn layout_wrapper_does_not_hide_story() {
    let a = parse(
        r#"<div class="right-sidebar"><article><p>Some important news about the city today.</p></article></div>"#,
        "en",
    );
    assert_eq!(a.text, "Some important news about the city today.");
}

#[test]
fn clean_body_and_keep_paragraphs() {
    let a = parse(
        r#"<title>A report on markets | News</title>
    <nav>Browse the stories and the other topics here.</nav>
    <article><p>The price of <b>oil</b> fell by 3%.</p>
    <script>do_not_include()</script><p>The euro rose against the dollar.</p></article>"#,
        "en",
    );
    assert_eq!(a.title, "A report on markets");
    assert_eq!(
        a.text,
        "The price of oil fell by 3%.\n\nThe euro rose against the dollar."
    );
    assert!(a.dates.is_empty());
}

#[test]
fn malformed_unicode_and_explicit_language() {
    let html = "<html lang='ja-JP'><article><p>日本の市場では本日株価が上昇しました。";
    let a = parse(html, "");
    assert_eq!(a.language, "ja");
    assert_eq!(a.text, "日本の市場では本日株価が上昇しました。");
    assert_eq!(parse(html, "az").language, "az");
    assert!(parse("<nav>no story</nav>", "en").text.is_empty());
}

#[test]
fn transcript_in_footer_survives_without_footer_boilerplate() {
    let html = r#"<article><footer><p>Subscribe to our daily updates about the latest news.</p>
        <div id="transcript"><p>Jane: Welcome to our weekly report.</p>
        <p>Joe: The bank raised rates again.</p></div>
        <p>All rights reserved by the publisher.</p></footer></article>"#;
    assert_eq!(
        parse(html, "en").text,
        "Jane: Welcome to our weekly report.\n\nJoe: The bank raised rates again."
    );
}

#[test]
fn slideshow_in_aside_does_not_include_recommendations() {
    let html = r#"<aside><div class="slideshow"><ul>
        <li><p>The first step is to collect the leaves.</p></li>
        <li><p>The second step is to arrange them in a vase.</p></li>
        <li><p>The final step is to add water to the vase.</p></li></ul></div>
        <p>There are more stories to read on this site.</p></aside>"#;
    assert_eq!(parse(html, "en").text,
        "The first step is to collect the leaves.\n\nThe second step is to arrange them in a vase.\n\nThe final step is to add water to the vase.");
}

#[test]
fn short_paragraphs_in_article_are_preserved() {
    assert_eq!(
        parse(
            "<article><p>速報です。</p><p>株価が上昇。</p></article>",
            "ja"
        )
        .text,
        "速報です。\n\n株価が上昇。"
    );
}

#[test]
fn slides_keep_headings_with_prose_and_skip_heading_only_promos() {
    let html = r#"<div class="slideshow"><ul>
        <li class="slide"><h2>Autumn leaves</h2><p>Place the leaves in a bowl.</p></li>
        <li class="slide"><h2>Video about an unrelated topic</h2><p></p></li>
        <li class="recommendedLinks"><h2>Follow these other links</h2></li>
    </ul></div>"#;
    assert_eq!(
        parse(html, "en").text,
        "Autumn leaves Place the leaves in a bowl."
    );
}

#[test]
fn each_slide_groups_its_visible_paragraphs() {
    let html = r#"<div class="slideshow"><ul>
        <li class="slide"><h2>Autumn leaves</h2><p>Place the leaves in a bowl.</p>
            <p>Choose a bowl that is wide enough.</p></li>
        <li class="slide"><h2>Video about an unrelated topic</h2>
            <div style="display: none"><p>Do not include the hidden title.</p></div></li>
        <li class="slide"><h2>Arrangement</h2><p>Spread the leaves from the center.</p></li>
        </ul></div>"#;
    assert_eq!(
        parse(html, "en").text,
        "Autumn leaves Place the leaves in a bowl. Choose a bowl that is wide enough.\n\nArrangement Spread the leaves from the center."
    );
}
