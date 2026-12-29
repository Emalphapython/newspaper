use emalpha_newspaper::parse;

const FIRST: &str =
    "The city council voted to approve the final budget on Tuesday after several months of debate.";
const LAST:&str="Members of the council will return to the city next week to discuss their plans for the coming year.";

#[test]
fn citations_stay_between_the_selected_paragraphs() {
    for (markup, citation) in [
        ("<figure><img src='a'><figcaption class='PhotoCMS_Caption'><p>Nguồn: Agency</p></figcaption></figure>", "Nguồn: Agency"),
        ("<div class='social-embed'><blockquote class='twitter-tweet'><p>More than forty local councils will be eligible for the new grants.<br>Funding starts in April.</p>— Office (@town) <a href='https://x.com/town/status/123'>May 2</a></blockquote></div>", "More than forty local councils will be eligible for the new grants. Funding starts in April. — Office (@town) May 2"),
    ] {
        let page = format!("<article><p>{FIRST}</p>{markup}<p>{LAST}</p></article>");
        assert_eq!(parse(&page,"en").text,format!("{FIRST}\n\n{citation}\n\n{LAST}"));
        for attr in ["hidden","rel='sponsored'"] {
            let unsafe_page=page.replace(markup,&markup.replacen("<p>", &format!("<p {attr}>"),1));
            assert_eq!(parse(&unsafe_page,"en").text,format!("{FIRST}\n\n{LAST}"));
        }
    }
}

#[test]
fn citations_exclude_paid_wrappers_and_unrelated_descendants() {
    for attr in [
        "class='paid-content'",
        "data-ad-slot='leaderboard'",
        "class='related'",
        "class='advertisement' data-ad-slot='citation'",
    ] {
        let caption=format!("<figure {attr}><img src='a'><figcaption class='PhotoCMS_Caption'><p>Nguồn: Agency</p></figcaption></figure>");
        let quote=format!("<div class='social-embed'><blockquote class='twitter-tweet'><p><span {attr}>More than forty</span> local councils will be eligible for the new grants.<br>Funding starts in April.</p>— Office (@town) <a href='https://x.com/town/status/123'>May 2</a></blockquote></div>");
        for markup in [caption, quote] {
            let page = format!("<article><p>{FIRST}</p>{markup}<p>{LAST}</p></article>");
            assert_eq!(
                parse(&page, "en").text,
                format!("{FIRST}\n\n{LAST}"),
                "{attr}"
            );
        }
    }
}

#[test]
fn closing_sources_follow_the_selected_last_paragraph() {
    for (markup, credit) in [
        ("Fonte <a href='https://agency.org'>Agency</a>", "Fonte Agency"),
        ("Fonte: Agency", "Fonte: Agency"),
        ("[Agency News]", "[Agency News]"),
        ("<b><span>Assessoria de imprensa</span></b>", "Assessoria de imprensa"),
        ("本文摘自出版社《<a href='https://book.org'>新書</a>》","本文摘自出版社《新書》"),
        ("<strong>Fuentes:</strong> <a href='https://example.org'>INEI</a>; <a href='https://bank.org'>BCRP</a>.", "Fuentes: INEI; BCRP."),
    ] {
        let page = format!("<div><p>{FIRST}</p><p>{LAST}</p><p>{markup}</p></div>");
        assert_eq!(parse(&page,"en").text, format!("{FIRST}\n\n{LAST}\n\n{credit}"));
        let hidden = page.replace(&format!("<p>{markup}"), &format!("<p hidden>{markup}"));
        assert_eq!(parse(&hidden,"en").text, format!("{FIRST}\n\n{LAST}"));
    }
}

#[test]
fn chart_credit_stays_with_its_figure() {
    let page = format!("<article><p>{FIRST}</p><figure><img src='a'><figcaption>Fonte: Wire</figcaption></figure><p>{LAST}</p></article>");
    assert_eq!(
        parse(&page, "en").text,
        format!("{FIRST}\n\nFonte: Wire\n\n{LAST}")
    );
    for attr in ["hidden", "class='related'", "data-ad-slot='inline'"] {
        assert_eq!(
            parse(&page.replace("<figure>", &format!("<figure {attr}>")), "en").text,
            format!("{FIRST}\n\n{LAST}")
        );
    }
}

#[test]
fn source_and_writer_precede_the_selected_opening() {
    let page=format!("<article><div class='main_content'><p><strong>来源：媒体</strong></p><p>文 | 王</p><p>{FIRST}</p><p>{LAST}</p></div></article>");
    assert_eq!(
        parse(&page, "en").text,
        format!("来源：媒体\n\n文 | 王\n\n{FIRST}\n\n{LAST}")
    );
    // The source itself is visible and was already selected independently
    // of a hidden byline before paired-credit recovery was introduced.
    let hidden_writer = page.replace("<p>文", "<p hidden>文");
    assert_eq!(
        parse(&hidden_writer, "en").text,
        format!("来源：媒体\n\n{FIRST}\n\n{LAST}")
    );
    assert_eq!(
        parse(
            &hidden_writer.replace("<p><strong>", "<p hidden><strong>"),
            "en"
        )
        .text,
        format!("{FIRST}\n\n{LAST}")
    );
}

#[test]
fn wire_signatures_follow_the_final_selected_paragraph() {
    for (html, credit) in [
        ("<strong>इनुपट- PTI</strong>", "इनुपट- PTI"),
        ("<em>Źródło: PAP</em>", "Źródło: PAP"),
        ("-ANI", "-ANI"),
    ] {
        let page =
            format!(r#"<div class="entry-content"><p>{FIRST}</p><p>{LAST}</p><p>{html}</p></div>"#);
        assert_eq!(
            parse(&page, "en").text,
            format!("{FIRST}\n\n{LAST}\n\n{credit}")
        );
        for attr in ["hidden", "data-ad-slot='end'", "class='related'"] {
            let bad = page.replace(&format!("<p>{html}"), &format!("<p {attr}>{html}"));
            assert_eq!(parse(&bad, "en").text, format!("{FIRST}\n\n{LAST}"));
        }
    }
}

#[test]
fn matching_location_precedes_the_first_selected_paragraph() {
    let page = format!(
        r#"<meta property="article:tag" content="Lisbon"><div><p class="loc">Lisbon</p><p>{FIRST}</p><p>{LAST}</p></div>"#
    );
    assert_eq!(
        parse(&page, "en").text,
        format!("Lisbon\n\n{FIRST}\n\n{LAST}")
    );
    assert_eq!(
        parse(&page.replacen("Lisbon", "Paris", 1), "en").text,
        format!("{FIRST}\n\n{LAST}")
    );
}

#[test]
fn linked_citations_remain_in_place() {
    let page = format!(
        r#"<div><p>{FIRST}</p><p class="paragraph-block">（出典：<a href="https://example.org">調査</a>、<a href="https://gov.org">研究所</a>）</p><p>{LAST}</p></div>"#
    );
    assert_eq!(
        parse(&page, "en").text,
        format!("{FIRST}\n\n（出典：調査、研究所）\n\n{LAST}")
    );
    for attr in ["hidden", "rel='sponsored'", "data-ad-slot='links'"] {
        let bad = page.replacen("<a ", &format!("<a {attr} "), 1);
        assert_eq!(parse(&bad, "en").text, format!("{FIRST}\n\n{LAST}"));
    }
}
