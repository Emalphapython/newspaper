use emalpha_newspaper::parse;

const LEAD: &str =
    "The council approved a new bridge on Monday after a public vote on the transport budget.";
const DETAIL: &str =
    "The bridge will open next July and will carry buses and bicycles across the river.";

fn story(attr: &str) -> String {
    format!("<div {attr}><article><p>{LEAD}</p><p>{DETAIL}</p></article></div>")
}

#[test]
fn an_ad_word_in_a_class_or_id_does_not_require_a_layout_exception() {
    let expected = format!("{LEAD}\n\n{DETAIL}");
    for key in ["class", "id"] {
        for label in [
            "ad",
            "ADS",
            "advertisement",
            "show_ads",
            "tag-block-ads-ats",
            "ad-screen-redesign:items-center",
            "new-ad-region",
        ] {
            let attr = format!(r#"{key}="{label}""#);
            assert_eq!(parse(&story(&attr), "en").text, expected, "{attr}");
        }
    }
}

#[test]
fn incidental_copy_does_not_displace_the_second_fact() {
    let html = story("class=ads").replace(
        "</p><p>",
        "</p><div class='ad'><p>Get a discount on a new subscription today.</p></div><p>",
    );
    let body = parse(&html, "en").text;
    assert_eq!(body.matches(LEAD).count(), 1);
    assert_eq!(body.matches(DETAIL).count(), 1);
    assert!(body.find(LEAD) < body.find(DETAIL));
}

#[test]
fn independent_exclusion_signals_still_apply() {
    for attr in [
        "class='ad related'",
        "class='promo-with-ads'",
        "class='ads' hidden",
        "id='ad' data-ad-slot='rail'",
        "class='ad paywall-paid-offer'",
        "class='ad paywall' data-paid='true'",
        "class='ad' data-access='members-only'",
    ] {
        assert!(parse(&story(attr), "en").text.is_empty(), "{attr}");
    }
}
