use emalpha_newspaper::parse;

#[test]
fn nested_news_form() {
    let text = "来自北京、天津、上海、深圳等地的256家企业到校招贤纳士，提供岗位11463个。此次供需见面会是本年度学校组织的规模最大、到校单位最多的一场招聘会。";
    let end = "据悉，该校2018年将有毕业生7052人，其中博士548人，硕士1780人，本科4724人。此前，该校已相继组织五场中小型集中招聘会。";
    let html = format!("<form name='_newscontent_fromname'><div id='vsb_content'><div class='v_news_content'><div><div><p>{text}</p><p>{end}</p></div></div></div></div></form><p>请遵守《互联网电子公告服务管理规定》及其他法律法规。<br>评论内容只代表网友个人观点，与本网站立场无关。</p>");
    assert_eq!(parse(&html, "en").text, format!("{text}\n\n{end}"));
    assert!(parse(
        &html.replace("<div id=", "<input type=email><div id="),
        "en"
    )
    .text
    .is_empty());
}
#[test]
fn news_with_comment_setting() {
    let text = "Dünyada laboratuvar ortamında üretilen kültür etine yönelik çalışmaların gıda güvenliği üzerindeki etkileri tartışılıyor.";
    let end = "Türkiye’nin gıda politikalarının yeniden ele alınması gerektiğini belirten yetkililer yerli üretimin korunmasını istedi.";
    let html = format!("<section class='news-detail-1 comment-section'><h1>Gıda politikaları</h1><div property='articleBody'><p>{text}</p><p>{end}</p></div></section>");
    assert_eq!(parse(&html, "tr").text, format!("{text}\n\n{end}"));
    assert!(parse(&html.replace("news-detail-1", "comments"), "tr")
        .text
        .is_empty());
}
