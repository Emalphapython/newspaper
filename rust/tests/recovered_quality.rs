use emalpha_newspaper::parse;
const A: &str =
    "The city council will make its decision about the new school in a meeting on Tuesday.";
const B: &str =
    "Residents have been asking for a new school on the west side of the river for several years.";

#[test]
fn ignore_publisher_promotions_but_keep_the_story() {
    for promo in [
    "<div class='donation-banner'><p class='donation-text'>Please support the journalism of our writers by making a small donation.</p></div>",
    "<div class='vdp-google-fonti'><p>Choose this paper as the preferred source in your search settings.</p></div>",
    "<div class='texto-extra'><p><strong>For daily updates on your phone, follow us <a href='https://chat.whatsapp.com/abc'>here</a>.</strong></p></div>",
    "<p class='has-text-align-center'><strong><a href='https://www.youtube.com/@paper'>Subscribe to our channel for more updates</a></strong></p>",
 ] {
    let html=format!("<article itemprop='articleBody'><p>{A}</p>{promo}<p>{B}</p></article>");
    assert_eq!(parse(&html,"en").text,format!("{A}\n\n{B}"));
 }
    let html=format!("<div class='news-reader__content'><p>{A}</p><p>Para acompanhar as notícias da cidade, baixe o aplicativo do jornal.</p></div>");
    assert_eq!(parse(&html, "pt").text, A);
    let prose = html.replace("baixe", "leia");
    assert!(parse(&prose, "pt").text.contains("leia"));
}

#[test]
fn keep_sibling_rich_text_groups_in_one_story() {
    for class in ["wpb_text_column", "tw-typography-prose"] {
        let section = |t| {
            format!("<section><div><div><div class='{class}'><div><p>{t}</p></div></div></div></div></section>")
        };
        let html=format!("<article>{}<div class='ad'><p>Advertising belongs outside the article.</p></div>{}</article>",section(A),section(B));
        assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
    }
}
#[test]
fn keep_streamed_sections_together() {
    let section = |t| {
        format!("<section><div><div><div class='payload-richtext'><p>{t}</p></div></div></div></section>")
    };
    let html = format!(
        r#"<body><!--$?--><template id="B:0"></template><div hidden id="S:0">{}{}</div><script>$RC("B:0","S:0")</script>"#,
        section(A),
        section(B)
    );
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}

#[test]
fn an_isolated_rich_text_block_cannot_replace_its_article() {
    let html = format!(
        r#"<body><!--$?--><template id="B:0"></template><div hidden id="S:0"><article><p>{A}</p><div class="payload-richtext"><p>{B}</p></div></article></div><script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}

#[test]
fn a_section_inserted_later_belongs_to_the_outer_story() {
    let html = format!(
        r#"<body><!--$?--><template id="B:0"></template>
        <div hidden id="S:0"><section><template id="P:1"></template></section>
        <section><div class="payload-richtext"><p>{B}</p></div></section></div>
        <div hidden id="S:1"><div class="payload-richtext"><p>{A}</p></div></div>
        <script>$RS("S:1","P:1")</script><script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}

#[test]
fn a_whole_section_inserted_later_keeps_the_shared_story() {
    let html = format!(
        r#"<body><!--$?--><template id="B:0"></template>
        <div hidden id="S:0"><template id="P:1"></template>
        <section><div class="payload-richtext"><p>{B}</p></div></section></div>
        <div hidden id="S:1"><section><div class="payload-richtext"><p>{A}</p></div></section></div>
        <script>$RS("S:1","P:1")</script><script>$RC("B:0","S:0")</script>"#
    );
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}

#[test]
fn article_id_does_not_group_header_and_author_cards_into_the_story() {
    let html=format!("<article id='article-body'><header><p>The writer is based in the capital and has covered this town for years.</p></header><div class='article-prose'><p>{A}</p><p>{B}</p></div><div class='author-card'><p>Learn about the author of this story and read their recent posts.</p></div></article>");
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}

#[test]
fn independent_page_builder_columns_can_hold_author_bios() {
    let html=format!("<article><div class='entry-content'><div class='wpb_text_column'><p>{A}</p><p>{B}</p></div></div><div class='author-card'><div class='wpb_text_column'><p>Learn about the author who wrote this story.</p></div></div></article>");
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}

#[test]
fn distinguish_entry_widgets_from_section_text() {
    let html=format!("<article itemprop='articleBody'><p>{A}</p><section class='widget below-content'><p>Other stories from the newsroom that you might like to read.</p></section><p>{B}</p><div class='entry-bottom'><div class='widget'><p>© All rights reserved by the publisher of this website.</p></div></div></article>");
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}
