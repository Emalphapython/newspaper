use emalpha_newspaper::parse;

#[test]
fn language_metadata_precedence_and_fallback() {
    for (html, expected) in [
        ("<html>", None),
        ("<html lang='zz'><meta name='lang' content='es'>", None),
        ("<html lang=''><meta name='lang' content='es'>", None),
        (
            "<html lang='fr-FR'><meta name='lang' content='es'>",
            Some("fr"),
        ),
        ("<meta name='Language' content='ES_mx'>", Some("es")),
        (
            "<meta name='lang' content='es'><meta http-equiv='Content-Language' content='DE'>",
            Some("de"),
        ),
        (
            "<meta http-equiv='Content-Language'><meta name='lang' content='es'>",
            None,
        ),
        ("<html lang='中'>", None),
    ] {
        let auto = parse(html, "");
        assert_eq!(auto.language, expected.unwrap_or("en"), "{html}");
        assert_eq!(auto.meta_lang.as_deref(), expected, "{html}");
        let explicit = parse(html, "ja");
        assert_eq!(explicit.language, "ja");
        assert_eq!(explicit.meta_lang.as_deref(), expected, "{html}");
    }
}
