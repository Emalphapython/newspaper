use emalpha_newspaper::parse;

const A: &str = "A comissão apresentou os detalhes do programa de desenvolvimento social e os resultados da consulta pública na reunião de ontem.";
const B: &str = "O novo projeto será discutido com os moradores de várias cidades da região durante as próximas semanas antes da votação.";

#[test]
fn taxonomy_labels_and_absent_breadcrumbs_do_not_hide_the_post() {
    for classes in [
        "post type-post tag-tarifa-social",
        "content-area category-red-social",
        "no-breadcrumbs",
    ] {
        let html = format!("<div class='{classes}'><article><p>{A}</p></article></div>");
        assert_eq!(parse(&html, "pt").text, A, "{classes}");
    }
    for classes in [
        "post type-post tag-tarifa-social share",
        "post type-post category-social-share",
        "social",
        "breadcrumbs",
        "promo-no-breadcrumbs",
        "tag-social",
    ] {
        let html = format!("<div class='{classes}'><article><p>{A}</p></article></div>");
        assert_eq!(parse(&html, "pt").text, "", "{classes}");
    }
}

#[test]
fn retry_distinguishes_sidebar_layout_from_a_sidebar_widget() {
    let html = |class: &str| {
        format!("<div class='has-side-ads {class}'><main><section class='article-body'><p>{A}</p><p>{B}</p></section></main></div>")
    };
    assert_eq!(
        parse(&html("has-sidebar-content"), "pt").text,
        format!("{A}\n\n{B}")
    );
    for classes in [
        "sidebar",
        "has-sidebar-content widget",
        "has-sidebar-content sidebar",
        "related",
        "has-sidebar-content recommended",
    ] {
        assert_eq!(parse(&html(classes), "pt").text, "", "{classes}");
    }
    assert_eq!(
        parse(&html("has-sidebar-content").replace("main", "div"), "pt").text,
        format!("{A}\n\n{B}")
    );
    let repeated = html("has-sidebar-content").replace(B, A);
    let text = parse(&repeated, "pt").text;
    assert!(text.starts_with(A));
    assert_eq!(
        text,
        parse(&repeated.replace("has-side-ads ", ""), "pt").text
    );
    assert!(parse(
        &repeated.replacen("<div ", "<div data-ad-slot='side' ", 1),
        "pt"
    )
    .text
    .is_empty());
    assert_eq!(parse(&html("has-sidebar-content paywall"), "pt").text, "");
}
