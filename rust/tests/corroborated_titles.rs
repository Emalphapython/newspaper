use emalpha_newspaper::parse;

#[test]
fn banner_heading_can_confirm_og_without_contributing_body_text() {
    let heading = "Debate de suspensión vuelve a postergarse";
    let html = format!(
        "<title>Informe vuelve a postergarse | Política | Diario</title>
         <meta property='og:title' content='{heading}'>
         <div role='banner'><div><header><h1>{heading}</h1>
         <p>Las noticias de la semana y la actualidad del país en un solo lugar.</p>
         </header></div></div>"
    );
    let article = parse(&html, "es");
    assert_eq!(article.title, heading);
    assert!(article.text.is_empty());
    assert_eq!(
        parse(
            &html
                .replace(heading, "Noticias del día")
                .replacen("Noticias del día", heading, 1),
            "es"
        )
        .title,
        "Informe vuelve a postergarse"
    );
}

#[test]
fn heading_expands_shared_metadata_with_an_internal_phrase() {
    let lead = "Ελβετία: Προβάδισμα του «ναι»";
    let tail = "για τις εξαγωγές όπλων";
    let heading = format!("{lead} στο δημοψήφισμα {tail}");
    let html = format!(
        "<title>{lead} {tail} | Νέα</title><meta property='og:title' content='{lead} {tail}'>
         <h1>{heading}</h1>"
    );
    assert_eq!(parse(&html, "el").title, heading);
    assert_eq!(
        parse(
            &html.replace(&heading, &format!("{lead} στο δημοψήφισμα για άλλα θέματα")),
            "el"
        )
        .title,
        format!("{lead} {tail}")
    );
}
