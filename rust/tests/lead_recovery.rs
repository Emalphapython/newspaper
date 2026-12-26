use emalpha_newspaper::parse;

const A: &str = "The city will now let all residents vote on the proposed new rail line.";
const B: &str =
    "The government will spend an additional billion dollars on the project in the coming year.";
const C: &str =
    "To subscribe to the archive, choose the plan that is right for you and sign up today.";

#[test]
fn public_archive_lead_wins_over_subscription_prompt() {
    let html = format!("<article><section class='section-lead'><span>{A}</span></section><section class='fade-text'>{B}</section><section class='paywall'><div class='notify-box'><p>{C}</p><p>{C}</p></div></section></article>");
    assert_eq!(parse(&html, "en").text, A);
    assert_eq!(
        parse(&html.replace("class='fade-text'", "hidden"), "en").text,
        A
    );
    assert!(parse(
        &html.replace("class='section-lead'", "class='section-lead' hidden"),
        "en"
    )
    .text
    .is_empty());
}

#[test]
fn editorial_leads_belong_only_to_their_own_story() {
    for lead in [
        "<p data-article-lead>LEAD</p>",
        "<div class='lead_container'><div class='lead'>LEAD</div></div>",
        "<div class='article__sapo'><p>LEAD</p></div>",
    ] {
        let html = format!("<main><article>{}</article><article>{}<div itemprop='articleBody'><p>{B}</p><p>{B}</p></div></article></main>",lead.replace("LEAD",C),lead.replace("LEAD",A));
        assert_eq!(
            parse(&html, "en").text,
            format!("{A}\n\n{B}\n\n{B}"),
            "{lead}"
        );
    }
}
