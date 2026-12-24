use emalpha_newspaper::parse;

const LEAD: &str = "The government said that it would continue to discuss the investment plan with local industry.";
const NEXT: &str =
    "The economic outlook for the coming year will depend on the outcome of these talks.";
const CAP: &str = "Shane Jones and Winston Peters";

#[test]
fn lead_figure_with_matching_description() {
    let html = format!("<article><div><figure class='photo-layout image'><img src='a.jpg' alt='{CAP}'><figcaption>{CAP}</figcaption></figure></div><p>{LEAD}</p><p>{NEXT}</p></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{CAP}\n\n{LEAD}\n\n{NEXT}")
    );
    for flag in [
        "hidden",
        "data-ad-slot='42'",
        "class='sponsored'",
        "class='ad-container'",
        "class='promo'",
        "data-is-premium='true'",
    ] {
        assert!(
            !parse(&html.replace("<div>", &format!("<div {flag}>")), "en")
                .text
                .contains(CAP)
        );
    }
}

#[test]
fn caption_between_selected_paragraphs() {
    let html = format!("<article><p>{LEAD}</p><figure class='c-media-item'><img src='a.jpg' alt=''><figcaption class='media__fig-caption'><span class='media__caption'>{CAP}</span></figcaption></figure><p>{NEXT}</p></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{LEAD}\n\n{CAP}\n\n{NEXT}")
    );
    assert!(!parse(&html.replace("<span ", "<span hidden "), "en")
        .text
        .contains(CAP));
}

#[test]
fn header_figure_bound_to_selected_article() {
    let header = format!("<header><h1>New investment talks</h1><div class='article__figure-wrapper'><figure class='c-media-item'><img src='a.jpg' alt='New investment talks'></figure><div class='article__figure-caption'>{CAP}</div></div></header>");
    let story = format!("<div class='content'><p>{LEAD}</p><p>{NEXT}</p></div>");
    let html = format!("<article>{header}{story}</article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{CAP}\n\n{LEAD}\n\n{NEXT}")
    );
    assert!(!parse(&html.replace("<header>", "<header hidden>"), "en")
        .text
        .contains(CAP));
}

#[test]
fn interrupted_opening_without_the_advertisement() {
    let html=format!("<div class='article-body'><div><div><p>The <span class='google-anno-t'>government</span> announced a five-year investment programme for the north of the country.</p><div class='google-anno-sc' role='link'>Personal finance offers</div></div></div><a href='/ad'><img src='banner.jpg'></a><div><p>{LEAD}</p><p>{NEXT}</p></div></div>");
    let text = parse(&html, "en").text;
    assert!(text.starts_with("The government announced"), "{text}");
    assert!(!text.contains("Personal finance offers"));
    assert!(!parse(&html.replace("<span ", "<span hidden "), "en")
        .text
        .contains("announced"));
}

#[test]
fn schedule_needs_selected_neighbors() {
    let event = "Friday 16 November: City Hall.";
    let html=format!("<article><div class='article-body-content'><div>{LEAD}</div><div>These meetings will be held at the following times and locations:</div><div><br></div><div>{event}</div><div>Monday 19 November: Riverside Community Theatre and Art Gallery.</div><div>{NEXT}</div></div></article>");
    assert!(parse(&html, "en").text.contains(event));
    assert!(
        !parse(&html.replace("<div>Friday", "<div hidden>Friday"), "en")
            .text
            .contains(event)
    );
}

#[test]
fn company_profile_immediately_above_selected_body() {
    let html=format!("<div><div>Founded in: <span>1984</span></div><div>Managing director: <span>John Doe</span></div><div><p>{LEAD}</p><p>{NEXT}</p></div></div>");
    assert!(parse(&html, "en")
        .text
        .starts_with("Founded in: 1984\n\nManaging director: John Doe"));
    assert!(
        !parse(&html.replace("<span>John", "<span hidden>John"), "en")
            .text
            .contains("John Doe")
    );
}
