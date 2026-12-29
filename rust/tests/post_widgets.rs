use emalpha_newspaper::parse_with_url;

const URL: &str = "https://paper.example/budget";
const TITLE: &str = "The regional assembly adopts a new tax budget";
const OPEN: &str =
    "The new budget increases local school spending by 12 percent over the next four years.";
const MAIN: &str = "The assembly agreed to raise the annual tax threshold in rural districts after officials revised their forecasts for the region. Families with more than two children will qualify for additional help each year.";
const END: &str =
    "The reforms will also allow another 720 small businesses to retain their tax credits.";
const OTHER: &str =
    "The weather service issued a storm warning for all coastal districts on Monday.";

fn widget(kind: &str, text: &str) -> String {
    format!("<div class='elementor-widget-{kind}' data-widget_type='{kind}.default'><div class='elementor-widget-container'>{text}</div></div>")
}

fn post(children: &str) -> String {
    format!("<title>{TITLE}</title><meta property='og:title' content='{TITLE}'><meta property='og:type' content='article'><meta property='og:url' content='{URL}/'><h1>{TITLE}</h1><article><div class='elementor' data-elementor-type='wp-post' data-elementor-id='42' data-elementor-post-type='post'><div class='e-con-inner'>{children}</div></div></article>")
}

fn editor(text: &str) -> String {
    widget("text-editor", &format!("<p>{text}</p>"))
}

fn story(columns: bool, extra: &str) -> String {
    let part = |heading: &str, text: &str| {
        if columns {
            let panel = widget("text-editor", &format!("<h3>{heading}</h3>{text}"));
            format!("<section><div><div><div class='elementor-widget-wrap'>{panel}</div></div></div></section>")
        } else {
            widget("heading", &format!("<h2>{heading}</h2>")) + &widget("text-editor", text)
        }
    };
    let lead = part("Education", &format!("<p>{OPEN}</p><table><tr><td><p>School allocation</p></td><td><p>£43 million</p></td></tr></table>"));
    let middle = part("Households", &format!("<p>{MAIN}</p>"));
    let end = part("Employment", &format!("<p>{END}</p>"));
    let ad = widget("advertisement", &format!("<p>{OTHER}</p>"));
    post(&format!("{lead}{ad}{middle}{end}{extra}"))
}

#[test]
fn one_post_across_heading_widgets_or_deep_columns() {
    for columns in [true, false] {
        let text = parse_with_url(&story(columns, ""), URL, "en").text;
        let mut rest = text.as_str();
        for part in [
            OPEN,
            "School allocation",
            "£43 million",
            "Households",
            MAIN,
            "Employment",
            END,
        ] {
            assert_eq!(text.matches(part).count(), 1, "{text}");
            rest = rest.split_once(part).unwrap().1;
        }
        assert!(!text.contains(OTHER), "{text}");
    }
}

#[test]
fn secondary_and_restricted_panels_cannot_extend_the_post() {
    let more = widget("text-editor", &format!("<h3>Forecast</h3><p>{OTHER}</p>"));
    for extra in [
        format!("<div data-elementor-type='wp-post' data-elementor-id='47' data-elementor-post-type='post'>{more}</div>"),
        format!("<section role='article'>{more}</section>"),
        format!("<section data-article-id='other'>{more}</section>"),
        format!("<div data-access='paid'>{more}</div>"),
        format!("<div hidden>{more}</div>"),
        format!("<section class='promo'>{more}</section>"),
        widget("heading","<h2><a href='/other'>Weather</a></h2>")+&more,
    ] {
        let text=parse_with_url(&story(false,&extra),URL,"en").text;
        assert!(text.contains(OPEN) && text.contains(END) && !text.contains(OTHER),"{extra}: {text}");
    }
}

#[test]
fn disputed_post_keeps_the_original_selection() {
    let page = story(false, "");
    for html in [
        page.replace("wp-post", "footer"),
        page.replace("type='post'", "type='elementor_library'"),
        page.replace("budget/", "other/"),
        page.replace(
            "<title>",
            "<meta itemprop='isAccessibleForFree' content='false'><title>",
        ),
    ] {
        let text = parse_with_url(&html, URL, "en").text;
        assert_eq!(text, MAIN);
    }
}

#[test]
fn selecting_the_row_keeps_corrections_and_qualifiers_even_across_an_ad() {
    let first = "The assembly approved a 12 percent rise in the local tax on farm sales in the region after the vote on Thursday.";
    let second = "The council plans to use the revenue from the increase in the tax to fund classrooms in the local primary schools.";
    let third = "The governor signed the annual budget in the capital on Friday and said the measure will be reviewed in the fall.";
    let veto = "Update: The governor vetoed the tax rise on Monday.";
    let ad = widget("advertisement", &format!("<p>{OTHER}</p>"));
    for (suffix, expected) in [
        (widget("heading", "<h2><a href='/law'>Read the amendment</a></h2>") + &widget("text-editor", &format!("<h3>Correction</h3><p>{veto}</p>")), "Correction\n\nUpdate: The governor vetoed the tax rise on Monday."),
        (editor(veto), veto),
        (widget("heading", "<h2><a href='/law'>Read the amendment</a></h2>") + &editor(veto), veto),
        (widget("heading", "<h2>Read the <a href='/law'>amendment</a></h2>") + &editor(veto), "Read the amendment\n\nUpdate: The governor vetoed the tax rise on Monday."),
        (widget("heading", "<h2><a href='/budget'>Amendment</a></h2>") + &editor(veto), veto),
        (widget("text-editor", &format!("<ul><li>{veto}</li></ul>")), veto),
        (widget("text-editor", "<table><tr><td><p>Revised estimate</p></td><td><p>0.2% increase</p></td></tr></table>"), "Revised estimate\n\n0.2% increase"),
        (widget("heading", "<h2>Final amendment</h2>") + &editor("Only loans above €500,000 will be taxed."), "Final amendment\n\nOnly loans above €500,000 will be taxed."),
    ] {
        let html = post(&(editor(first) + &editor(second) + &ad + &editor(third) + &suffix));
        let text = parse_with_url(&html, URL, "en").text;
        assert_eq!(text, [first, second, third, expected].join("\n\n"));
    }
}

#[test]
fn a_second_editor_needs_an_unbroken_public_sequence() {
    let extension = editor(OTHER);
    let base = editor(MAIN);
    assert_eq!(
        parse_with_url(&post(&(base.clone() + &editor(END))), URL, "en").text,
        format!("{MAIN}\n\n{END}")
    );
    let link = "<h2><a href='/other'>Forecast</a></h2>";
    for extra in [
        format!("{link}{extension}"),
        widget("heading", link) + &widget("image", "<img src='/storm.png'>") + &extension,
        widget("heading", link) + &extension + &editor("High winds will disrupt air traffic and close the main airport until late Tuesday."),
        format!("<section role='feed'>{extension}</section>"),
        format!("<section data-password-protected='true'>{extension}</section>"),
        format!("<section style='max-height:0;overflow:hidden'>{extension}</section>"),
        format!("<section aria-label='Related stories'>{extension}</section>"),
        format!("<section class='recommended'>{extension}</section>"),
        widget("text-editor", &format!("<p><a href='/other'>Forecast</a></p><p>{OTHER}</p>")),
    ] {
        assert_eq!(parse_with_url(&post(&(base.clone() + &extra)), URL, "en").text, MAIN, "{extra}");
    }
    let html = post(&(base + &extension));
    for page in [
        html.replace("<article>", "<article data-post-url='/other'>"),
        html.replace(
            "data-elementor-id",
            "data-post-url='/other' data-elementor-id",
        ),
        html.replace("<article>", "<article><div role='comment'>"),
    ] {
        assert_eq!(parse_with_url(&page, URL, "en").text, MAIN, "{page}");
    }
}

#[test]
fn never_introduce_a_changed_number_or_a_missing_negation() {
    for claim in [
        "The change in the value of bank shares was <span class='share-price'>−</span>2.4% after the vote on Thursday.",
        "The change in the value of bank shares was 1<span class='share-price'>.</span>2% after the vote on Thursday.",
        "The rate on pension contributions stood at 1<a href='#note'>2</a>% according to provisional estimates.",
        "The subsidy will <span class='share'>not</span> be available to families with a second home in the capital.",
    ] {
        let text = parse_with_url(&post(&(editor(MAIN) + &editor(claim))), URL, "en").text;
        assert_eq!(text, MAIN, "{claim}");
    }
}

#[test]
fn new_claims_do_not_lose_short_corrections_or_table_labels() {
    let correction = "Correction: Parliament rejected that increase.";
    let label = "For the rejected draft only.";
    let ad = widget("advertisement", &format!("<p>{OTHER}</p>"));
    for (extra, claim, qualifier) in [
        (editor(label) + &editor(OPEN), OPEN, label),
        (editor(OPEN) + &widget("text-editor", &format!("<h4>Correction</h4><p>{correction}</p>")), OPEN, correction),
        (editor(OPEN) + &ad + &editor(correction), OPEN, correction),
        (format!("<h2>{label}</h2>") + &editor(OPEN), OPEN, label),
        (widget("text-editor", &format!("{label}<p>{OPEN}</p>")), OPEN, label),
        (widget("text-editor", &format!("<p>{OPEN}</p><table><caption>{label}</caption><tr><td><p>School allocation</p></td><td><p>£43 million</p></td></tr></table>")) + &editor(END), "£43 million", label),
        (widget("text-editor", &format!("<p>{OPEN}</p><table><tr><td>School allocation</td><td><p>£43 million</p></td></tr></table>")) + &editor(END), "£43 million", "School allocation"),
    ] {
        let text = parse_with_url(&post(&(editor(MAIN) + &extra)), URL, "en").text;
        assert!(text.contains(MAIN) && (!text.contains(claim) || text.contains(qualifier)), "{text}");
    }
}

#[test]
fn a_generated_heading_id_can_describe_shares() {
    let heading = "Estimated share dilution in 2030";
    let more = widget(
        "text-editor",
        &format!("<h3 id='estimated-share-dilution-in-2030'><b>{heading}</b></h3><p>{END}</p>"),
    );
    let html = post(
        &(editor(MAIN)
            + &widget("table-of-contents", "<nav>Contents</nav>")
            + &widget("spacer", "")
            + &more),
    );
    assert_eq!(
        parse_with_url(&html, URL, "en").text,
        format!("{MAIN}\n\n{heading}\n\n{END}")
    );
    for html in [
        html.replace("estimated-share-dilution-in-2030", "share-buttons"),
        html.replace("<h3", "<h3 hidden"),
        html.replace("<b>", "<b data-access='paid'>"),
    ] {
        assert_eq!(parse_with_url(&html, URL, "en").text, MAIN);
    }
}

#[test]
fn keep_short_qualifiers_at_both_edges_of_the_new_selection() {
    let opening = post(&(widget("heading", "<h2>Rejected</h2>") + &editor(OPEN) + &editor(MAIN)));
    assert_eq!(
        parse_with_url(&opening, URL, "en").text,
        format!("Rejected\n\n{OPEN}\n\n{MAIN}")
    );
    let closing = post(&(editor(MAIN) + &editor(OPEN) + &editor("Vetoed")));
    assert_eq!(
        parse_with_url(&closing, URL, "en").text,
        format!("{MAIN}\n\n{OPEN}\n\nVetoed")
    );
}

#[test]
fn an_inline_edit_hidden_by_a_stylesheet_must_not_reverse_a_claim() {
    let markup = "<p>The assembly did <span class='withdrawn'>not </span>approve the amendment following a vote by all local legislators.</p>";
    let base = editor(MAIN);
    for style in [
        "display:none",
        "visibility:hidden",
        "text-decoration:line-through",
    ] {
        let sheet = format!("<style>.withdrawn{{{style}}}</style>");
        for page in [
            sheet.clone() + &post(&(base.clone() + &widget("text-editor", markup))),
            post(&(base.clone() + &widget("text-editor", &(sheet + markup)))),
        ] {
            assert_eq!(parse_with_url(&page, URL, "en").text, MAIN, "{style}");
        }
    }
    let eligible = "<style>.other{display:none}</style>".to_owned()
        + &post(&(base + &widget("text-editor", markup)));
    assert!(parse_with_url(&eligible, URL, "en")
        .text
        .contains("did not approve"));
}

#[test]
fn the_style_of_a_navigation_widget_cannot_suppress_the_other_editors() {
    let hidden_nav = widget("table-of-contents", "<div class='closed'>Index</div>");
    let html = post(&(editor(MAIN) + &hidden_nav + &editor(END)));
    let sheet = format!(
        "<style>/* {} */ .closed {{display:none}}</style>",
        "layout note ".repeat(20)
    );
    assert_eq!(
        parse_with_url(&(sheet + &html), URL, "en").text,
        format!("{MAIN}\n\n{END}")
    );
}
