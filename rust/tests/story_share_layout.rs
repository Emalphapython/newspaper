use emalpha_newspaper::parse;

#[test]
fn sharing_controls_can_sit_beside_the_story() {
    let story = "В городе открыли новую библиотеку после двух лет ремонта. Читатели смогут получить книги во всех отделениях района.";
    let html = format!(
        r#"<h1>Открытие библиотеки</h1><section class="single__text-share"><div class="single__main-content"><p class="single__lead">{story}</p><p>По словам директора, читальные залы будут работать до восьми часов вечера каждый день.</p></div><div class="share"><p>Поделиться новостью с друзьями в социальных сетях и подписаться на наши новости.</p></div></section>"#
    );
    for prefix in ["single", "feature"] {
        let article = parse(&html.replace("single", prefix), "ru");
        assert!(article.text.contains(story), "{}", article.text);
        assert!(!article.text.contains("Поделиться"));
    }
}
