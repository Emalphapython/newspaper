use emalpha_newspaper::parse;

const FIRST: &str =
    "The city council voted to approve the final budget on Tuesday after several months of debate.";
const LAST:&str="Members of the council will return to the city next week to discuss their plans for the coming year.";

#[test]
fn source_lines() {
    for (markup, credit) in [
        (
            "<hr><p>Forrás: <a href='https://example.org'>The regional agency</a></p>",
            "Forrás: The regional agency",
        ),
        (
            "<p><em><sub>Con información de Latinus</sub></em></p>",
            "Con información de Latinus",
        ),
        (
            "<p>Fonte: <a href='https://www.example.org/news'>example.org</a></p>",
            "Fonte: example.org",
        ),
    ] {
        let page=format!("<body class='has-mobile-share'><article><p>{FIRST}</p><p>{LAST}</p>{markup}</article></body>");
        assert_eq!(
            parse(&page, "en").text,
            format!("{FIRST}\n\n{LAST}\n\n{credit}")
        );
        let hidden = page.replace(markup, &markup.replace("<p>", "<p hidden>"));
        assert!(!parse(&hidden, "en").text.contains(credit));
    }
}

#[test]
fn opening_credits() {
    for (markup,credit) in [
        ("<p class='c-self-generated'>Ce contenu est généré automatiquement à partir des données de notre partenaire Météo France</p><div><h1>Local forecast</h1>","Ce contenu est généré automatiquement à partir des données de notre partenaire Météo France"),
        ("<div class='news-source-header'><div class='news-source-line'>출처: Thanh Nien</div><div class='news-source-line'>날짜: 2026. 12. 18.</div><div class='news-source-line'><a href='https://example.org'>원문보기</a></div></div>","출처: Thanh Nien"),
    ] {
        let page=format!("<section>{markup}<p>{FIRST}</p><p>{LAST}</p></section>");
        let s=parse(&page,"en").text;
        assert!(s.starts_with(credit) && s.ends_with(&format!("{FIRST}\n\n{LAST}")),"{s}");
    }
}

#[test]
fn embedded_quote() {
    let page=format!("<article><p>{FIRST}</p><p><blockquote class='twitter-tweet'>The new rules for office attendance will change the way we work. https://t.co/dTYUVt7aJW</p><p>— Prabhat (@PK230290) <a href='https://x.com/PK230290/status/12345'>December 16, 2026</a></blockquote></p><p>{LAST}</p></article>");
    let s = parse(&page, "en").text;
    assert_eq!(
        s.matches("— Prabhat (@PK230290) December 16, 2026").count(),
        1,
        "{s}"
    );
}

#[test]
fn source_after_chart() {
    let page=format!("<article><p>{FIRST}</p><figure><strong>Annual investments by sector</strong></p><p>mld zł</p><div><p>Banki <strong>3,9</strong></p></div><div><p>Other industries <strong>1,1</strong></p></div><figcaption>Źródło: NBP, obliczenia własne.</figcaption></figure><p>{LAST}</p></article>");
    let s = parse(&page, "en").text;
    assert!(
        s.contains("Other industries 1,1\n\nŹródło: NBP, obliczenia własne."),
        "{s}"
    );
}

#[test]
fn closing_sources() {
    for (markup,credit) in [
 ("<p>Πηγή DW</p>","Πηγή DW"),
 ("<p>AKI PÁIR</p>","AKI PÁIR"),
 ("<div data-ad-slot='in_article'><template>Buy now</template></div><p>記事ソース：<a href='https://wire.org'>Newswire</a>、<a href='https://example.org'>Reuters</a></p>","記事ソース：Newswire、Reuters"),
 ]{
 let page=format!("<article id='tm-tts-content'><p>{FIRST}</p><p>{LAST}</p>{markup}</article>");
 assert_eq!(parse(&page,"en").text,format!("{FIRST}\n\n{LAST}\n\n{credit}"));
 }
}

#[test]
fn referenced_author() {
    let page=format!("<article><p>{FIRST}</p><p>{LAST}</p><div id='author-section'><i aria-hidden='true'></i>Argus Media (1)</div><div class='article-note'><p>(1) The agency provides weekly analysis on market prices across the region.</p></div></article>");
    assert!(parse(&page, "en")
        .text
        .contains("Argus Media (1)\n\n(1) The agency"));
}

#[test]
fn credit_must_be_visible_and_editorial() {
    for attr in ["hidden", "class='sponsored'", "aria-hidden='true'"] {
        let page = format!("<article><p>{FIRST}</p><p>{LAST}</p><p {attr}>Πηγή DW</p></article>");
        assert!(!parse(&page, "en").text.contains("Πηγή DW"));
    }
}

#[test]
fn caption_with_matching_dateline() {
    let page=format!("<article><div><figure><img src='x'><figcaption class='fig-caption'>The commission announced its decision at the press conference on Wednesday (9/12). ANTARA/Editor</figcaption></figure></div><div><div id='newsPost_content'><p>Padang (ANTARA) - {FIRST}</p><p>{LAST}</p></div></div></article>");
    let s = parse(&page, "en").text;
    assert!(s.contains("ANTARA/Editor\n\nPadang"), "{s}");
}

#[test]
fn disclosure_after_description() {
    let page=format!("<article><div class='Article-Description'>{FIRST}</div><aside>Purchase now</aside><div class='Affiliate-Note'><div class='Html-Block'>Affiliate-Links enthalten eine Provision.</div></div><p>{LAST}</p></article>");
    let s = parse(&page, "en").text;
    assert!(
        s.contains("Affiliate-Links") && !s.contains("Purchase now"),
        "{s}"
    );
}

#[test]
fn adjacent_publication_sources() {
    let page = format!("<article><h1>Annual report</h1><p>المصدر: <!-- -->الجزيرة</p><time datetime='2026-01-01'>January</time><div data-story-text='true'>{FIRST} {LAST}</div></article>");
    assert_eq!(
        parse(&page, "en").text,
        format!("المصدر: الجزيرة\n\n{FIRST} {LAST}")
    );
    let page = format!("<article><p>{FIRST}</p><p>{LAST}</p><p><strong>Source:</strong> <a href='https://example.com'>International Business Times</a></p></article>");
    assert_eq!(
        parse(&page, "en").text,
        format!("{FIRST}\n\n{LAST}\n\nSource: International Business Times")
    );
    assert!(!parse(&page.replace("<a ", "<a rel='sponsored' "), "en")
        .text
        .contains("International Business Times"));
}

#[test]
fn inline_photo_with_retained_credit() {
    let caption = "The minister presents the new report to the committee.";
    let page = format!("<article><p>{FIRST}</p><p class='shortcode-media'><img src='x'><small class='media-caption'>{caption}</small><small class='media-photo-credit'>Photo: X</small></p><p>{LAST}</p></article>");
    assert_eq!(
        parse(&page, "en").text,
        format!("{FIRST}\n\n{caption} Photo: X\n\n{LAST}")
    );
    assert!(!parse(
        &page.replace(
            "<small class='media-caption'",
            "<small hidden class='media-caption'"
        ),
        "en"
    )
    .text
    .contains(caption));
}

#[test]
fn interview_photo_table() {
    let caption = "TS. Nguyễn Thị Hương, Cục trưởng Cục Thống kê";
    let page=format!("<article><table class='MASTERCMS_TPL_TABLE'><tr><td><amp-img src='x'></td></tr><tr><td class='media-caption'>{caption}</td></tr></table><p><strong>{FIRST}</strong></p><p>{LAST}</p></article>");
    assert_eq!(
        parse(&page, "en").text,
        format!("{caption}\n\n{FIRST}\n\n{LAST}")
    );
    assert!(!parse(&page.replace("<table ", "<table hidden "), "en")
        .text
        .contains(caption));
}
