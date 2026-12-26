//! The requested article is also the featured story on a section page.
//! A second, longer card can win the normal prose score on the same input.
use emalpha_newspaper::parse_with_url;

const URL: &str = "https://example.org/economy/debt";
const HEAD: &str = "Subida de la deuda arriesga el grado de inversión";
const LEAD: &str = "La agencia advirtió que la deuda pública pone en riesgo la calificación del país. La economía crece más despacio y el Gobierno afronta mayores costes de financiación.";
const OTHER: &str = "El banco central mantuvo sin cambios el tipo de interés en el seis por ciento y adelantó que lo conservará en ese nivel durante buena parte del año próximo. El consejo señaló que la inflación ha repuntado en los últimos meses y todavía existen riesgos para los precios de los alimentos y de la energía.";

fn page(body: &str) -> String {
    format!(
        r#"<title>Diario</title><h1>Economía</h1>
        <article><header><h4><a href="/economy/debt/">{HEAD}</a></h4></header>
        {body}</article>
        <section><article><span>17 de diciembre de 2026</span><div>
        <h3><a href="/economy/rates/">El banco mantiene los tipos</a></h3>
        <span class="text">{OTHER}</span></div></article></section>"#
    )
}

#[test]
fn a_unique_link_identifies_the_report_when_the_page_title_is_generic() {
    let lead = LEAD.replace("deuda pública", "<strong>deuda pública</strong>");
    let html = page(&format!("<p class=lead><blockquote><p>{lead}</p><footer>Por la redacción</footer><footer>26 de Diciembre de 2026 a las 08:14</footer></blockquote></p>"));
    let a = parse_with_url(&html, URL, "es");
    assert_eq!(a.text, LEAD);
    assert_eq!(a.title, HEAD);
    assert_eq!(a.publish_date.as_deref(), Some("2026-12-26T08:14:00"));
}

#[test]
fn a_plain_report_keeps_both_paragraphs_and_never_takes_the_neighbor_date() {
    let extra = "El informe dejó la perspectiva en negativa.";
    let html = page(&format!("<p>{LEAD}</p><p>{extra}</p>"))
        .replace("h4", "h2")
        .replace("/economy/debt/", URL);
    let a = parse_with_url(&html, URL, "es");
    assert_eq!(a.text, format!("{LEAD}\n\n{extra}"));
    assert_eq!(a.title, HEAD);
    assert_eq!(a.publish_date, None);
}

#[test]
fn an_unverified_or_hidden_card_cannot_redirect_the_parser() {
    let html = page(&format!("<p>{LEAD}</p>"));
    for changed in [
        html.replace("/economy/debt/", "https://other.org/economy/debt"),
        html.replace("/economy/debt/", "/economy/debt?different=1"),
        html.replace("/economy/debt/", "/economy/debt-report"),
        html.replace("/economy/debt/", "#"),
        html.replacen("<article>", "<article data-status=deleted>", 1),
        html.replacen("<article>", "<article hidden>", 1),
        html.replace("<header>", "<header aria-hidden=true>"),
        html.replace("<header>", "<header data-sponsored=true>"),
        html.replace("<h3>", "<h3 hidden>"),
        html.replace("<span class=\"text\">", "<span class=\"text\" hidden>") + &format!("<article><p>{OTHER}</p></article>"),
        html.replace("/economy/rates/", "/economy/"),
        html.replace("<span class=\"text\">", "<span itemprop='articleBody'>"),
        html.replace("Diario", "El banco mantiene los tipos"),
        html.replace("<h1>Economía", "<h1>El banco mantiene los tipos"),
        format!("<script type='application/ld+json'>{{\"@type\":\"NewsArticle\",\"url\":\"{URL}\",\"articleBody\":\"{OTHER}\"}}</script>{html}"),
        html.replace("El banco mantiene los tipos", HEAD),
        html.replacen("<a href=", "<a data-status=deleted href=", 1),
        html.replace("<p>", "<p data-access=members-only>"),
        format!("<base href='https://other.org/'>{html}"),
        format!("<link rel=canonical href='/economy/other'>{html}"),
        format!("<meta property='og:title' content='A different story'>{html}"),
        format!("<meta name='og:url' content='https://example.org/other'>{html}"),
        format!("<meta property='article:published_time' content='2021-02-18'>{html}"),
        format!("{html}<article><h3><a href='{URL}'>A second report</a></h3></article>"),
    ] {
        let a = parse_with_url(&changed, URL, "es");
        assert_ne!(a.title, HEAD, "{changed}");
        assert_ne!(a.text, LEAD, "{changed}");
    }
}

#[test]
fn only_a_valid_visible_date_on_the_winning_story_can_be_used() {
    for (attrs, stamp, expected) in [
        (
            "",
            "29 de febrero de 2024 a las 07:15",
            Some("2024-02-29T07:15:00"),
        ),
        ("", "29 de febrero de 2025 a las 07:15", None),
        ("", "11 de marzo de 2026 a las 29:15", None),
        ("", "1 de enero de 0001 a las 11:00", None),
        ("class=hidden", "26 de junio de 2026 a las 07:15", None),
        ("data-private=true", "26 de junio de 2026 a las 07:15", None),
        (
            "itemprop=dateModified",
            "26 de junio de 2026 a las 07:15",
            None,
        ),
        ("class=updated", "26 de junio de 2026 a las 07:15", None),
    ] {
        let html = page(&format!("<p>{LEAD}</p><footer {attrs}>{stamp}</footer>"));
        let a = parse_with_url(&html, URL, "es");
        assert_eq!(a.text, LEAD);
        assert_eq!(a.publish_date.as_deref(), expected, "{attrs} {stamp}");
    }
}

#[test]
fn a_self_link_does_not_replace_a_longer_article_or_an_unlinked_owner() {
    let html = page(&format!("<p>{LEAD}</p>"));
    for changed in [
        html.replace("<a href=\"/economy/rates/\">El banco mantiene los tipos</a>", "El banco mantiene los tipos"),
        html.replace("<div>", "<div><p>La decisión llegó tras una larga reunión de los principales bancos comerciales del país.</p>").replace("<span class=\"text\">", "<p>").replace("</span></div>", "</p></div>"),
    ] {
        let a = parse_with_url(&changed, URL, "es");
        assert!(a.text.contains(OTHER), "{}", a.text);
    }
}
