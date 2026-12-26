use emalpha_newspaper::parse;

#[test]
fn wordpress_single_post_revealed_on_ready() {
    let first = "調查指出，台灣人曾於購物決策時參考建議，隨著生成式人工智慧與代理式商務加速發展，各大平台相繼在台推出購物服務。";
    let last =
        "本文盤點導購客服、會員行銷、企業代理到代理支付等布局，三個關鍵情報看懂零售電商新戰場。";
    let html = format!(
        r#"<head><script>jQuery(document).ready(function($) {{ $('body').show(); }});</script></head><body style="display: none;" class="single-post has-breadcrumbs"><div class="breadcrumbs"><p>首頁與新聞</p></div>
        <div class="type-post status-publish hentry"><div class="articleRight">
        <h1 class="articleRight_title">購物調查</h1><div class="article_txt">
        <p class="wp-block-paragraph">{first}</p><p class="wp-block-paragraph">{last}</p>
        </div></div></div></body>"#
    );
    assert!(parse(&html.replace(".show();", ".hide();"), "zh")
        .text
        .is_empty());
    assert_eq!(parse(&html, "zh").text, format!("{first}\n\n{last}"));
}
