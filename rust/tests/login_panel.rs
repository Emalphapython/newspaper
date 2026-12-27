use emalpha_newspaper::parse;

#[test]
fn membership_perks_do_not_replace_the_public_preview() {
    let preview = "地元の鉄道会社は来年の春から新しい車両を導入すると発表した。通勤時間帯には列車の本数も増やす...";
    let page = format!(
        "<article><div class='article-body'><p>{preview}</p></div>\
         <div class='m-login'><div class='m-login__precautions'>この先は会員のみです。</div>\
         <div class='m-login__message'><ul><li>登録した新聞記事を保存できる</li>\
         <li>会員限定のお知らせが届く</li><li>地域のイベントを検索できる</li>\
         </ul></div></div></article>"
    );
    assert_eq!(parse(&page, "ja").text, preview);
    for absent in [page.replace(preview, ""), page.replace("<p>", "<p hidden>")] {
        assert!(parse(&absent, "ja").text.is_empty());
    }
}
