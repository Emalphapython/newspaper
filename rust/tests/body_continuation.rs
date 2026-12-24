use emalpha_newspaper::parse;

const OPEN: &str = "The central bank set a new limit on the amount of money that banks can lend.";
const CLOSE: &str = "The new rules take effect at the beginning of the next fiscal year.";

#[test]
fn numbered_pages_share_only_their_own_story() {
    let html = format!("<main><section class='post'>
    <div class='page' data-page='1' data-page-url='/policy'><p>{OPEN}</p></div></section><section class='post'>
    <div class='page' data-page='2' data-page-url='/policy'><p>{CLOSE}</p>
    <div class='today-headline-widget'><header><h2>Günün Manşetleri</h2><a href='/news'>All headlines</a></header></div></div>
    <div class='page' data-page='1' data-page-url='/other'><p>Elsewhere, a second election was called by the government on Friday.</p></div>
    </section></main>");
    assert_eq!(parse(&html, "en").text, format!("{OPEN}\n\n{CLOSE}"));
}

#[test]
fn linked_source_introduces_a_quotation() {
    let source = "The national bank is preparing to lower interest rates in January";
    let html = format!(
        "<article><p>{OPEN}</p><p>The Journal reports <a>{source}</a></p>
    <blockquote><p>{CLOSE}</p></blockquote><p>Other articles <a>{source}</a></p></article>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{OPEN}\n\nThe Journal reports {source}\n\n{CLOSE}")
    );
}

#[test]
fn linked_prices_and_bulleted_details_in_the_story() {
    let fare = "東京機票｜限量下殺$11,688";
    let detail = "• 市區與機場巴士 48 小時無限搭";
    let pass = "城巴旅行者兩日通票可無限次乘搭市區及機場巴士路線";
    let html = format!(
        "<article><p>{OPEN}</p><p>👉<a>{fare}</a></p>
    <p>{detail}<br><a>{pass}</a></p><p>👉<a>相關報導</a></p><p>{CLOSE}</p></article>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{OPEN}\n\n👉{fare}\n\n{detail}\n\n{pass}\n\n{CLOSE}")
    );
}
