use emalpha_newspaper::parse;

const A: &str = "A comissão apresentou os detalhes do programa de desenvolvimento social e os resultados da consulta pública na reunião de ontem.";
const B: &str = "O novo projeto será discutido com os moradores de várias cidades da região durante as próximas semanas antes da votação.";

#[test]
fn distinguish_share_layouts_from_share_buttons() {
    for (outer, inner) in [
        ("post type-post share-simple", "post-wrapper-content"),
        ("post type-post bp-horizontal-share", "entry-content"),
        ("entry share", "entry-inner"),
    ] {
        let html = format!("<div class='{outer}'><div class='{inner}'><p>{A}</p></div></div>");
        assert_eq!(parse(&html, "pt").text, A, "{outer}");
        assert_eq!(parse(&html.replace(inner, "buttons"), "pt").text, "");
        assert_eq!(parse(&html.replace(outer, "share"), "pt").text, "");
        assert_eq!(
            parse(&html.replace(outer, &format!("{outer} promo")), "pt").text,
            ""
        );
    }
}

#[test]
fn main_wrappers_can_name_navigation() {
    for layout in [
        "id='navigation-content' role='main'",
        "class='sin-menu-principal'",
    ] {
        let html = format!("<div {layout}><article><p>{A}</p><p>{B}</p></article></div>");
        assert_eq!(parse(&html, "pt").text, format!("{A}\n\n{B}"), "{layout}");
        assert_eq!(
            parse(&html.replace(layout, "id='navigation-content'"), "pt").text,
            ""
        );
        assert_eq!(
            parse(&html.replace(layout, "class='menu-principal'"), "pt").text,
            ""
        );
    }
}
