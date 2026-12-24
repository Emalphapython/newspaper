use emalpha_newspaper::parse;
const A: &str =
    "The central bank announced its decision this morning following the scheduled meeting.";
const B: &str = "The increase of one percentage point exceeds all estimates published last week.";
#[test]
fn body_before_premium() {
    let html=format!("<meta property='og:description' content='{A}'><p class='news-lead-text'>{A}</p><article class='news-article-body'><div class='news-body-text'>{B}</div><div class='contentPremium' hidden>Restricted paragraph should not reach the output.</div></article>");
    let out = parse(&html, "en").text;
    assert!(out.contains(A) && out.contains(B) && !out.contains("Restricted"));
}
#[test]
fn plain_wire_with_source() {
    let html=format!("<meta property='og:description' content='{A}...'><div class='newsBox'>{A}<br><div>ADVERTISEMENT</div><br>{B}<p>Source: Wire</p></div><div><p>Newsletter registration for daily news and updates on financial instruments on the markets.</p><p>By clicking here I agree to receive emails and offers from the publishing company.</p></div>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{A}\n\n{B}\n\nSource: Wire")
    );
}
#[test]
fn preview_before_guest_notice() {
    let html=format!("<meta property='og:description' content='{A}…'><article><section><p>{A}…</p><div class='guestNotice'><a href='/user/login/'>Login</a></div></section></article><div><p>Other articles in this series are available at the following times.</p><p>2026/01/12 10:30</p><p>2026/01/15 12:30</p></div>");
    assert_eq!(parse(&html, "en").text, format!("{A}…"));
    assert!(!parse(&html.replace("<section>", "<section hidden>"), "en")
        .text
        .contains(A));
}

#[test]
fn preview_excludes_the_long_notice_and_padding() {
    let html=format!("<meta property='og:description' content='{A}…'><article><p>                                                              Save</p><section><p>{A}…</p><div class='guestNotice'><p>Subscribe today for special offers and exclusive subscriber articles.</p><a href='/user/login/'>Login</a></div></section></article><div><p>Other articles in this series are available at the following times.</p><p>2026/01/12 10:30</p><p>2026/01/15 12:30</p></div>");
    assert_eq!(parse(&html, "en").text, format!("{A}…"));
}

#[test]
fn inline_wire_links_keep_their_words() {
    let html=format!("<meta property='og:description' content='{A}...'><div class='newsBox'>{A}<br>Trading in <a href='/copper'>copper</a> and lithium surged in early trading.<br><p>Source: Wire</p></div>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{A}\n\nTrading in copper and lithium surged in early trading.\n\nSource: Wire")
    );
}

#[test]
fn explicitly_public_section_precedes_paid_continuation() {
    let html=format!("<div class='article-text'><div class='free-content'><h2>Metals market</h2><p>{A}</p></div><div class='paywalled-content'><p>{B}</p></div></div><div><p>Support us by subscribing to our premium edition and gain access to more tools.</p><p>We offer daily analysis and investment advice for readers around the world.</p></div>");
    assert_eq!(parse(&html, "en").text, format!("Metals market\n\n{A}"));
    assert!(!parse(
        &html.replace("class='free-content'", "hidden class='free-content'"),
        "en"
    )
    .text
    .contains(A));
}
