use emalpha_newspaper::parse;

#[test]
fn paywall_faq_is_not_the_story() {
    let text = parse(r#"<div class="article-teaser"><div class="tdb_single_subtitle"><p>The banks have seen a number of changes in their communications departments since the deal was announced.</p></div></div>
    <div class="paywallContainer"><div class="wall__paywall"><details><summary>Cancellation</summary><p>You can cancel your subscription at any time from the account settings on the website.</p><p>The subscription will remain active until the end of the current billing period.</p></details></div></div>
    <div class="article-sidebar-box"><p>Get the stories of the day and the best deals in the newsletter we send to your inbox at the start of the day.</p></div>"#, "en").text;
    assert!(text == "The banks have seen a number of changes in their communications departments since the deal was announced.","{text}");
}

#[test]
fn group_prose_in_columns_before_contact_card() {
    let text = parse(r#"<section class="bt_bb_section">
    <div><header><h4>Inspection</h4><div class="bt_bb_headline_subheadline">The engineers check the equipment in the factory to detect faults early.<br><br>These checks are part of the regular maintenance schedule.</div></header></div>
    <div><header><h4>Repair</h4><div class="bt_bb_headline_subheadline">The team checks the cause of a breakdown before ordering parts.<br><br>They are responsible for the safety of the workers.</div></header></div>
    <div><header><h4>Production</h4><div class="bt_bb_headline_subheadline">The plant depends on these repairs to keep the production line running.<br><br>Even minor delays can disrupt an entire shift at the factory.</div></header></div>
    </section><section><h2>Join us</h2><p>We are looking for candidates for the apprenticeship program at the factory in the city and we want to hear from you about your plans for the future and the opportunities you would like to explore with us.</p><a href="mailto:apply@example.org">Apply</a></section>"#, "en").text;
    assert!(
        text.contains("engineers")
            && text.contains("breakdown")
            && text.contains("plant depends")
            && !text.contains("apprenticeship"),
        "{text}"
    );
}
