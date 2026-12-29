use emalpha_newspaper::parse_with_url;

const URL: &str = "https://news.example/harvest";
const TITLE: &str = "Cooperativas revisan las exportaciones de fruta";
const INTRO: &str = "El ministerio publicó un informe sobre las exportaciones de fruta y el destino de los envíos este año.";
const FIRST: &str =
    "Las ventas de las cooperativas subieron un 23% tras el acuerdo comercial de enero.";
const LAST: &str =
    "Los productores esperan un segundo envío en marzo y contratarán a treinta trabajadores.";
const ITEM: &str = "Perú recibirá 3.200 toneladas.";

fn page() -> String {
    format!(
        r#"<title>{TITLE}</title>
        <meta property="og:url" content="{URL}">
        <meta property="og:type" content="article">
        <meta property="og:title" content="{TITLE}">
        <meta property="og:description" content="{INTRO}">
        <script type="application/ld+json">{{"@type":"NewsArticle","url":"{URL}",
        "headline":"{TITLE}","articleBody":"{FIRST}Destinos{ITEM}{LAST}"}}</script>
        <main><article><header><h1>{TITLE}</h1><h2>{INTRO}</h2></header>
        <news-fragment data-template="copy"></news-fragment></article></main>
        <template id="copy"><div>
        <p>{FIRST}</p><div><p>Subscribe for breaking news</p></div>
        <h2>Destinos</h2><ul><li>{ITEM}</li></ul><p>{LAST}</p></div></template>"#
    )
}

#[test]
fn lazy_article_rebuilds_the_corroborated_body() {
    let html = page().replace("<p>Las ventas", "<p><a href='/markets'>Las</a> ventas");
    let a = parse_with_url(&html, URL, "es");
    assert_eq!(a.title, TITLE);
    assert_eq!(
        a.text,
        format!("{INTRO}\n\n{FIRST}\n\nDestinos\n\n{ITEM}\n\n{LAST}")
    );
}

#[test]
fn a_template_is_not_evidence_on_its_own() {
    for (old, new) in [
        ("data-template=\"copy\"", "data-template=\"other\""),
        ("<news-fragment", "<news-fragment hidden"),
        ("<template ", "<template data-private='true' "),
        ("<p>Las ventas", "<p style='display:none'>Las ventas"),
        ("<li>Perú", "<li>Brasil"),
        ("<template ", "<div id='copy'></div><template "),
        ("\"url\":", "\"isAccessibleForFree\":false,\"url\":"),
        ("\"url\":", "\"status\":\"draft\",\"url\":"),
        (
            "\"url\":",
            "\"mainEntityOfPage\":\"https://news.example/other\",\"url\":",
        ),
        ("\"articleBody\":", "\"otherText\":"),
        (
            "<main>",
            "<main><aside><div data-template='copy'></div></aside>",
        ),
    ] {
        let a = parse_with_url(&page().replace(old, new), URL, "es");
        assert!(
            !a.text.contains(FIRST) && !a.text.contains(LAST),
            "{new} {}",
            a.text
        );
    }
}

#[test]
fn do_not_publish_a_stale_price_when_an_extra_paragraph_corrects_it() {
    let html = page().replace(
        "<h2>Destinos",
        "<p>Corrección: el aumento fue de 2,3%, no del 23%.</p><h2>Destinos",
    );
    let text = parse_with_url(&html, URL, "es").text;
    assert!(!text.contains(FIRST) || text.contains("2,3%"), "{text}");
}

#[test]
fn a_break_cannot_combine_two_amounts() {
    let html = page()
        .replace(ITEM, "Ventas: 32005000")
        .replace("<li>Ventas: 32005000", "<li>Ventas: 3200<br>5000");
    assert!(!parse_with_url(&html, URL, "es").text.contains("32005000"));
}

#[test]
fn presentation_and_access_conflicts_prevent_recovery() {
    for (from, to) in [
        ("\"url\":", "\"isMembersOnly\":true,\"url\":"),
        (
            "<news-fragment",
            "<news-fragment data-publication-status='draft'",
        ),
        ("<template id", "<template data-article-url='/other' id"),
        ("<template id", "<template data-story-url='/other' id"),
        ("<template id", "<template data-visible='false' id"),
        (
            "<template id",
            "<template data-requires-subscription='true' id",
        ),
    ] {
        let text = parse_with_url(&page().replace(from, to), URL, "es").text;
        assert!(!text.contains(FIRST), "{to} {text}");
    }
}

#[test]
fn formatting_must_not_join_the_old_and_new_price() {
    for markup in [
        "<del>2</del><ins>3</ins>%",
        "<span>2</span><span>3</span>%",
        "<s>2</s>3%",
    ] {
        let html = page().replace(
            "<p>Las ventas de las cooperativas subieron un 23%",
            &format!("<p>Las ventas de las cooperativas subieron un {markup}"),
        );
        let text = parse_with_url(&html, URL, "es").text;
        assert!(!text.contains("23%"), "{text}");
    }
}

#[test]
fn unaccounted_figures_and_contradictory_headings_are_not_lost() {
    let notice = "Corrección. El dato corresponde al 2,3%, no al 23%.";
    for variant in [
        page().replace(
            "<h2>Destinos",
            &format!("<div><p>{notice}</p></div><h2>Destinos"),
        ),
        page().replace(
            "<h2>Destinos",
            &format!("<blockquote>{notice}</blockquote><h2>Destinos"),
        ),
        page().replace("<article>", &format!("<article><h1>{notice}</h1>")),
        page().replace(&format!("<title>{TITLE}"), &format!("<title>{notice}")),
    ] {
        let text = parse_with_url(&variant, URL, "es").text;
        assert!(!text.contains(FIRST) || text.contains("2,3%"), "{text}");
    }
}

#[test]
fn a_correction_can_be_in_a_separate_container_without_any_figures() {
    let correction =
        "Corrección. Las cooperativas anularon el anuncio. No hubo acuerdo ni nuevos envíos.";
    for html in [
        page().replace(
            "</div></template>",
            &format!("</div><p>{correction}</p></template>"),
        ),
        page().replace(
            "<h2>Destinos",
            &format!("<div><p>{correction}</p></div><h2>Destinos"),
        ),
    ] {
        let text = parse_with_url(&html, URL, "es").text;
        assert!(!text.contains(FIRST) || text.contains(correction), "{text}");
    }
}
