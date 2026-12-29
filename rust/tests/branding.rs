use emalpha_newspaper::parse;
#[test]
fn branded_page_shell_is_not_an_ad_slot() {
    let first="The town will open the new railway station in the centre of the city in time for the summer holidays.";
    let last="The first train will leave from the eastern platform on the morning of the opening ceremony.";
    let html = format!(
        r#"<div class="site-ads-branding"><div class="site-ads-branding__content"><div class="site-ads-branding__content-inner"><h1>Opening day</h1><main><div data-info="{{&quot;premium&quot;:&quot;free&quot;}}"><p>{first}</p><div class="ad"><p>{first}</p></div><p>{last}</p></div></main></div></div></div>"#
    );
    let text = parse(&html, "en").text;
    assert_eq!(
        text,
        parse(&html.replace(r#"class="ad""#, r#"class="block""#), "en").text
    );
    assert!(text.starts_with(first) && text.ends_with(last));
    let slot = html.replace(r#"class="ad""#, r#"class="ad" data-ad-slot="brand""#);
    assert_eq!(parse(&slot, "en").text, format!("{first}\n\n{last}"));
    for blocked in [
        html.replace("<main>", "<section>"),
        html.replace("<main>", "<main hidden>"),
        html.replace("<p>", "<div>").replace("</p>", "</div>"),
        html.replace("free", "paid"),
        html.replace("<h1>", "<h1 class=paywall>"),
        html.replace("site-ads-branding\"", "site-ads-branding promo\""),
    ] {
        assert_eq!(parse(&blocked, "en").text, "");
    }
}
