use emalpha_newspaper::parse;

const FIRST: &str =
    "Government spending now accounts for almost one quarter of the national economy.";
const LAST: &str =
    "As noted by researchers in their report, spending remains high despite a strong economy.";

#[test]
fn visible_source_between_selected_paragraphs() {
    let source = "Source: Independent Budget Office";
    let block = format!("<div class='media-element-container'><a href='chart.png'><img src='chart.png'></a><div class='img-caption'>{source}</div></div>");
    let page = format!("<article><p>{FIRST}</p>{block}<p>{LAST}</p></article>");
    assert_eq!(
        parse(&page, "en").text,
        format!("{FIRST}\n\n{source}\n\n{LAST}")
    );
    for flag in ["hidden", "class='sponsored'", "aria-hidden='TRUE'"] {
        let ad = page.replace(&block, &format!("<div {flag}>{block}</div>"));
        assert!(!parse(&ad, "en").text.contains(source));
    }
}

#[test]
fn short_styled_paragraph_after_heading() {
    let intro = "村で育った女性（84）は、<b>休まずに働く生活</b>を続けてきた。";
    let page=format!("<article><div class='original-v2'><h2 class='np-heading'>低賃金で働き続けた女性の人生</h2><div class='np-text indent'>{intro}</div><div class='np-text indent'>第2次世界大戦後の日本の農村部で育った女性は、18歳の時に仕事を見つけるため上京した。</div><div class='np-text'>家族の生活を支えるために工場などで長時間にわたって働き続けていた。</div></div></article>");
    assert_eq!(
        parse(&page, "ja").text.matches("休まずに働く生活").count(),
        1
    );
    assert!(!parse(&page.replace("<b>", "<b hidden>"), "ja")
        .text
        .contains("休まずに働く生活"));
}

#[test]
fn opening_after_photo() {
    let page=format!("<div class='gr_contenido_de_articulo'><div class='videoholder'><img alt='{FIRST}'><p class='gr_pie_de_foto'>{FIRST} Credit: Reporter</p></div><div class='gr_texto_articulo'>{LAST}</div></div>");
    let text = parse(&page, "en").text;
    assert_eq!(text.matches(LAST).count(), 1, "{text}");
    assert!(!parse(
        &page.replace(
            "class='gr_texto_articulo'",
            "hidden class='gr_texto_articulo'"
        ),
        "en"
    )
    .text
    .contains(LAST));
}

#[test]
fn chart_description_matches_alt() {
    let caption = "ABC Company earnings ratio as of November 2026";
    let page=format!("<article class='bodyItems-wrapper'><p>{FIRST}</p><figure><a href='image'><img alt='{caption}'></a><figcaption>{caption}</figcaption></figure><h3>Revenue and liquidity outlook</h3><p>{LAST}</p></article>");
    assert_eq!(parse(&page, "en").text.matches(caption).count(), 1);
}

#[test]
fn only_editorial_image_labels_are_recovered() {
    for markup in [
        "<span data-ad-slot='in_article'>Paid offer</span>",
        "<div class='d-none'>Paid offer</div>",
        "<noscript>Paid offer</noscript>",
        "<a href='/other'>Paid offer</a>",
        "<span>Paid<br>offer</span>",
    ] {
        let page = format!("<article class='original-v2'><p>{FIRST}</p><div class='np-image'>{markup}</div><p>{LAST}</p></article>");
        assert_eq!(
            parse(&page, "en").text,
            format!("{FIRST}\n\n{LAST}"),
            "{markup}"
        );
    }
}

#[test]
fn visible_cover_before_selected_opening() {
    let label = "The president and the prime minister attend the opening session.";
    for block in [
        format!("<div class='foto-com-creditos'><img src='pic.jpg'><div class='legenda-foto'>{label}</div></div>"),
        format!("<div class='InlineImage-imageEmbed'><div class='InlineImage-wrapper'><div class='InlineImage-imagePlaceholder'></div><div><div class='InlineImage-imageEmbedCaption'>{label}</div></div></div></div>"),
    ] {
        let page = format!("<article><section class='conteudo-noticia'>{block}<div class='group'><p>{FIRST}</p><p>{LAST}</p></div></section></article>");
        assert_eq!(parse(&page, "en").text, format!("{label}\n\n{FIRST}\n\n{LAST}"));
        for flag in ["hidden", "data-sponsored='true'", "data-access='paid'"] {
            let marked = page.replacen("<div class=", &format!("<div {flag} class="), 1);
            assert!(!parse(&marked, "en").text.contains(label), "{flag}");
        }
    }
}

#[test]
fn cover_disclosure_after_credits() {
    let note = "注：本文封面图由AI生成";
    let page = format!("<div class='article-content'><p>{FIRST}</p><p>{LAST}</p><p>编辑：格林</p><p>校对：王玥</p><p>制作：小茉</p><p>审核：许闻</p><p><span>{note}</span></p></div>");
    assert_eq!(
        parse(&page, "zh").text,
        format!("{FIRST}\n\n{LAST}\n\n{note}")
    );
    for markup in ["<span hidden>", "<span data-ad-slot='footer'>"] {
        assert!(!parse(&page.replace("<span>", markup), "zh")
            .text
            .contains(note));
    }
}

#[test]
fn descriptions_between_selected_blocks() {
    let caption="The prime minister attends the final session during a summit at the hotel. (Pool Photo via AP)";
    for block in [
        format!("<table><tr><td><img src='x'></td></tr><tr><td class='media-caption'>{caption}</td></tr></table>"),
        format!("<div class='elem_pic'><img src='x'><p class='pic_caption'>{caption}</p></div>"),
        format!("<aside></aside><figure class='wp-block-image'><img alt='{caption}'><button class='lightbox-trigger'></button><figcaption class='wp-element-caption'>{caption} Source: <a>paper</a></figcaption></figure>"),
    ]{
        let page=format!("<article class='entry-content'><p>{FIRST}</p>{block}<p>{LAST}</p></article>");
        assert_eq!(parse(&page,"en").text,format!("{FIRST}\n\n{caption}\n\n{LAST}"));
        let marked=page.replace("<img ","<img data-sponsored='true' ");
        assert!(!parse(&marked,"en").text.contains(caption));
    }
    let page=format!("<article id='FITTArticle'><div class='FeaturedMedia'><aside class='FeaturedVideo'><img src='x'><span>{caption}</span></aside></div><p>{FIRST}</p><p>{LAST}</p></article>");
    assert_eq!(
        parse(&page, "en").text,
        format!("{caption}\n\n{FIRST}\n\n{LAST}")
    );
    assert!(!parse(&page.replace("<span>", "<span hidden>"), "en")
        .text
        .contains(caption));
}

#[test]
fn visible_caption_before_numbered_heading() {
    let page=format!("<article class='entry-content'><div><p>{FIRST}</p></div><figure><img src='x'><noscript>other</noscript><figcaption>جانب من الجولة داخل المصنع.</figcaption></figure><div><span>٢</span><h2>Long term outlook for spending</h2></div><p>{LAST}</p></article>");
    assert_eq!(
        parse(&page, "en").text,
        format!(
            "{FIRST}\n\nجانب من الجولة داخل المصنع.\n\nLong term outlook for spending\n\n{LAST}"
        )
    );
}
