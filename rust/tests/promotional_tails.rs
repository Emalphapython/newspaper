use emalpha_newspaper::parse;

#[test]
fn skip_linked_newsletter_pitch_inside_story() {
    let text = parse(r#"<article>
    <p>The board announced the publication of its financial results in the city today.</p>
    <p><em><a href="/subscribe">Abonnieren Sie unsere IT-Newsletter</a> und verpassen Sie keine aktuellen Nachrichten aus der Branche.</em></p>
    <p>The newsletter will include a copy of the report for the benefit of all residents.</p>
    </article>"#, "en").text;
    assert!(text.contains("board announced") && text.contains("will include"));
    assert!(!text.contains("Abonnieren"));
}

#[test]
fn skip_finance_app_pitch_without_removing_credit_or_risk_warning() {
    let text = parse(r#"<article>
    <p>The board announced the publication of its financial results in the city today.</p>
    <p>The shares have risen by more than five percent since the start of this year.</p>
    <p>Investasi di Aplikasi Trading Terbaik - Test</p>
    <p>Test adalah pioneer aplikasi investasi saham yang dirancang untuk membantu investor mengambil keputusan.</p>
    <p>Beli Saham di Sini</p>
    <p>(Reporter Smith)</p>
    <p>DISCLAIMER</p>
    <p>Investasi saham mengandung risiko dan seluruhnya menjadi tanggung jawab pribadi.</p>
    </article>"#, "en").text;
    assert!(
        text.contains("shares have risen")
            && text.contains("Reporter Smith")
            && text.contains("mengandung risiko"),
        "{text}"
    );
    assert!(
        !text.contains("Aplikasi") && !text.contains("pioneer") && !text.contains("Beli"),
        "{text}"
    );
}

#[test]
fn keep_reporting_about_investment_apps() {
    let text = parse(
        r#"<article>
    <p>The company announced a major revision of the local regulations on Monday.</p>
    <p>Investasi di Aplikasi Trading Terbaik - Test</p>
    <p>The ministry has opened a formal inquiry into the company after several complaints.</p>
    <p>Pantau Berita Kripto di Aplikasi Test</p>
    <p>Investasi saham mengandung risiko dan seluruhnya menjadi tanggung jawab pribadi.</p>
    </article>"#,
        "en",
    )
    .text;
    assert!(
        text.contains("Trading Terbaik")
            && text.contains("formal inquiry")
            && text.contains("mengandung risiko")
    );
    assert!(!text.contains("Pantau Berita"));
}
