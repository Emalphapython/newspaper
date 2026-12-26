use emalpha_newspaper::parse;

#[test]
fn newsletter_form_cannot_outscore_a_short_report() {
    let first = "The exchange lifted trading limits on the first day of the public offering.";
    let last = "The refinery will be the first to list under the new rules.";
    let html = format!(
        r#"<main>
        <div><div class="paragraph"><div><p>{first}</p></div></div>
             <div class="paragraph"><div><p>{last}</p></div></div></div>
        <section aria-labelledby="daily-newsletter-title">
            <h2 id="daily-newsletter-title">Weekly roundup</h2>
            <p>Get a digest of the weekly news and our best stories in your inbox.</p>
            <p>Join readers from across the world who read our reports every day.</p>
            <form><input type="email"></form>
            <p>You agree to the terms and conditions of the service when you join.</p>
        </section></main>"#
    );
    assert_eq!(parse(&html, "en").text, format!("{first}\n\n{last}"));
}
#[test]
fn newsletter_without_a_signup_can_be_the_story() {
    let text = "The exchange lifted trading limits on the first day of the public offering.";
    let html =
        format!(r#"<section aria-labelledby="daily-newsletter-title"><p>{text}</p></section>"#);
    assert_eq!(parse(&html, "en").text, text);
}
