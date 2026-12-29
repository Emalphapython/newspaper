use emalpha_newspaper::parse;

const TITLE: &str = "Copper and nickel rally in Dover";
const LEAD: &str =
    "The price of copper and nickel rose in Dover on the last day of trading before the holiday.";
const HEADING: &str = "Copper and nickel prices yesterday";
const END: &str =
    "The local market will reopen on Tuesday, when the latest figures are due to be announced.";
const ROWS: [&str; 4] = [
    "10g copper €12.34",
    "1kg copper €1,234",
    "10g nickel €56.78",
    "1kg nickel €5,678",
];

fn page(cards: bool) -> String {
    let list = |rows: &[&str]| {
        let items = rows
            .iter()
            .map(|line| {
                let (label, amount) = line.split_once(" €").unwrap();
                format!("<li><div>{label}</div><div><sup>€</sup>{amount}</div></li>")
            })
            .collect::<String>();
        format!("<ul>{items}</ul>")
    };
    let panel = if cards {
        let card = |name: &str, rows: &[&str]| {
            format!(
                "<div><p>{name} in Dover</p>{}<div><a href='/prices'>More</a></div></div>",
                list(rows)
            )
        };
        format!("<div><p>{HEADING}</p></div><div><div>{}{}</div></div><a class='toggle' href='#'>Show</a>", card("Copper", &ROWS[..2]), card("Nickel", &ROWS[2..]))
    } else {
        format!("<h2>{HEADING}</h2>{}", list(&ROWS))
    };
    format!("<h1>{TITLE}</h1><div><p>{LEAD}</p><section>{panel}</section><p>{END}</p></div>")
}

#[test]
fn grouped_prices_are_owned_by_the_selected_report() {
    for cards in [false, true] {
        let html = page(cards);
        let rows = if cards {
            format!(
                "Copper in Dover\n\n{}\n\nNickel in Dover\n\n{}",
                ROWS[..2].join("\n\n"),
                ROWS[2..].join("\n\n")
            )
        } else {
            ROWS.join("\n\n")
        };
        let expected = format!("{LEAD}\n\n{HEADING}\n\n{rows}\n\n{END}");
        assert_eq!(parse(&html, "en").text, expected);
        let badge =
            format!("<a href='/different-story'><span class='story-locked'></span></a>{html}");
        assert_eq!(parse(&badge, "en").text, expected);
        let inline = html
            .replace("<sup>€</sup>", "<sup>£</sup>")
            .replace("10g copper", "<span>10g</span> copper");
        assert_eq!(parse(&inline, "en").text, expected.replace('€', "£"));
    }
}

#[test]
fn reject_unrelated_or_unavailable_price_groups() {
    let html = page(true);
    for other in [
        html.replace(TITLE, "Local market to reopen on Tuesday"),
        html.replace(LEAD, END),
        html.replace("1kg copper", "10g copper"),
        html.replace("10g nickel", "10g copper"),
        html.replace("<section>", "<section class='story-locked'>"),
        html.replace("<section>", "<section data-visible='false'>"),
        html.replace("<section>", "<section data-requires-subscription='true'>"),
        html.replace("<section>", "<section data-article-id='other'>"),
        html.replace("<section>", "<section itemtype='https://schema.org/Offer'>"),
        html.replace("<section>", "<section data-ticker='true'>"),
        html.replace("<section>", "<section role='timer'>"),
        format!("<meta name='access' content='paid'>{html}"),
        format!(
            "<script type='application/ld+json'>{{\"isAccessibleForFree\":false}}</script>{html}"
        ),
        format!("<script type='application/json'>{{\"isLocked\":true}}</script>{html}"),
        html.replace("10g nickel", "10g aluminium"),
        html.replace("<section>", "<section data-article-url='/other'>"),
        html.replace("<section>", "<section class='live-ticker'>"),
        html.replace("<section>", "<section aria-live='polite'>"),
        html.replace("<section>", "<section class='offer-list'>"),
        html.replace("<section>", "<section class='sponsored'>"),
        html.replace("<ul>", "<ul data-premium='true'>"),
        html.replace("<ul>", "<ul style='display:none'>"),
        html.replace("<ul>", "<ul aria-hidden='true'>"),
        html.replace("<ul>", "<article><ul>")
            .replace("</ul>", "</ul></article>"),
        html.replace("<sup>", "<sup hidden>"),
        html.replace("10g copper", "<a href='/buy'>10g copper</a>"),
        html.replace("class='toggle'", "class='toggle' disabled"),
        html.replace("href='#'", "href='/unlock'"),
        html.replace("href='#'", "href='#' aria-disabled='true'"),
        html.replace("href='#'", "href='#' onclick='subscribe()'"),
        html.replace("href='#'", "href='#' data-href='/pay'"),
        html.replace("<li>", "<li>Buy now"),
        html.replace("<li>", "<li><button>Buy now</button>"),
        html.replace("€</sup>12.34", "€</sup>12.34 per month"),
    ] {
        let body = parse(&other, "en").text;
        assert!(!body.contains('€'), "{other} => {body}");
    }
}

#[test]
fn single_subject_breakdown_ignores_earlier_footnotes() {
    let html = page(false)
        .replace("Copper and nickel rally", "Copper rises")
        .replace("Copper and nickel prices", "Copper prices")
        .replace("copper and nickel", "copper")
        .replace("10g nickel", "50g copper")
        .replace(
            "<li><div>1kg nickel</div><div><sup>€</sup>5,678</div></li>",
            "",
        );
    let expected = format!("{}\n\nCopper prices yesterday\n\n10g copper €12.34\n\n1kg copper €1,234\n\n50g copper €56.78\n\n{END}", LEAD.replace("copper and nickel","copper"));
    for page in [
        html.clone(),
        html.replace("<sup>€</sup>", "€"),
        html.replace("<sup>€</sup>", "€")
            .replace("<li>", "<li class='row'>"),
        format!(
            "<aside><ul><li><div>Note</div><div><sup>1</sup>2010</div></li></ul></aside>{html}"
        ),
        format!("<nav><ul><li><div>Ticket</div><div><sup>€</sup>95.30</div></li></ul></nav>{html}"),
    ] {
        assert_eq!(parse(&page, "en").text, expected);
    }
}

#[test]
fn group_dates_and_units_stay_with_their_prices() {
    let html = page(true)
        .replace(
            "<section>",
            "<div></div><script></script><style></style><section>",
        )
        .replace(
            "Copper in Dover",
            "28 December 2026</p><p><span>Copper</span> per pound",
        )
        .replace("Nickel in Dover", "28 December 2025</p><p>Nickel per tonne")
        .replace("</div></li>", "<img alt=''></div></li>");
    let expected = format!(
        "{LEAD}\n\n{HEADING}\n\n28 December 2026\n\nCopper per pound\n\n{}\n\n28 December 2025\n\nNickel per tonne\n\n{}\n\n{END}",
        ROWS[..2].join("\n\n"),
        ROWS[2..].join("\n\n")
    );
    assert_eq!(parse(&html, "en").text, expected);
}

#[test]
fn ambiguous_quotes_are_never_inserted_unqualified() {
    let html = page(false);
    let cue = format!("<h2>{HEADING}</h2>");
    for other in [
        html.replace("<sup>€</sup>12.34", "€12<sup>34</sup>"),
        html.replace("<sup>€</sup>12.34", "€12<span class='cents'>34</span>"),
        html.replace("12.34", "12.34<sup>2</sup>"),
        html.replace("10g copper", "10<sup>3</sup>g copper"),
        html.replace("10g copper", "<span>2022</span><span>10g copper</span>"),
        html.replace(
            "12.34",
            "<span style='text-decoration:line-through'>12.34</span>",
        ),
        html.replace("12.34", "12.34 2022"),
        html.replace("10g copper", "10<img alt='kg'> copper"),
        html.replace("1kg copper", "10 g Copper"),
        html.replace("<section>", "<div>2022 only</div><section>"),
        html.replace("<section>", "<img alt='2022 only'><section>"),
        html.replace(
            "</section>",
            "</section><small>Correction: prices in thousands</small>",
        ),
        html.replace("</h2>", "</h2><div>2022 only</div>"),
        html.replace("</ul>", "</ul><small>Values in thousands</small>"),
        html.replace("</h2>", "</h2><h5>Only valid before 2022</h5>"),
        html.replace(&cue, "")
            .replace("</ul>", &format!("</ul>{cue}")),
    ] {
        let text = parse(&other, "en").text;
        assert!(!text.contains('€'), "{other} => {text}");
        assert!(text.starts_with(LEAD) && text.ends_with(END), "{text}");
    }
}

#[test]
fn corrections_keep_their_order_and_paragraphs() {
    let correction = "The newsroom has corrected the earlier figures in this table to account for a currency conversion error.";
    let html = page(false);
    let corrected = html.replace("</h2>", &format!("</h2><p>{correction}</p>"));
    let expected = format!("{LEAD}\n\n{HEADING}\n\n{correction}\n\n{END}");
    assert_eq!(parse(&corrected, "en").text, expected);
    let after = html.replace("</ul>", &format!("</ul><p>{correction}</p>"));
    assert_eq!(
        parse(&after, "en").text,
        format!(
            "{LEAD}\n\n{HEADING}\n\n{}\n\n{correction}\n\n{END}",
            ROWS.join("\n\n")
        )
    );
    let within = html
        .replace("<h2>", "<p>")
        .replace("</h2>", &format!(". {correction}</p>"));
    let text = parse(&within, "en").text;
    assert!(text.contains(&format!("{HEADING}. {correction}")), "{text}");
}

#[test]
fn price_cards_cannot_borrow_rows_or_ignore_linked_qualifiers() {
    let page = page(true)
        .replace(">More<", ">View more<")
        .replace("href='#'", "href='javascript:void(0);'");
    let expected = format!(
        "{LEAD}\n\n{HEADING}\n\nCopper in Dover\n\n{}\n\nNickel in Dover\n\n{}\n\n{END}",
        ROWS[..2].join("\n\n"),
        ROWS[2..].join("\n\n")
    );
    assert_eq!(parse(&page, "en").text, expected);
    assert_eq!(
        parse(&page.replace("1,234", "1 234"), "en").text,
        expected.replace("1,234", "1 234")
    );
    let unchanged = format!("{LEAD}\n\n{HEADING}\n\n{END}");
    for attrs in [
        "role='article'",
        "role='comment'",
        "data-post-url='/other'",
        "itemscope itemtype='https://schema.org/NewsArticle'",
    ] {
        let other = page.replace("<div><p>Nickel", &format!("<div {attrs}><p>Nickel"));
        assert_eq!(parse(&other, "en").text, unchanged, "{attrs}");
    }
    for other in [
        page.replacen("<ul>", "<a href='/archive'>2022 prices only</a><ul>", 1),
        page.replacen("<ul>", "<a href='/other'><ul>", 1)
            .replacen("</ul>", "</ul></a>", 1),
        page.replacen("View more", "Values in thousands", 1),
        page.replacen("View more", "Source: regional survey", 1),
        page.replacen("View more", "Correction to earlier rates", 1),
        page.replacen("View more", "View more 2022", 1),
        page.replace(">Show<", ">Last quarter<"),
        page.replace("Copper in Dover", "<span>Dec 2</span><span>2022</span>"),
    ] {
        assert_eq!(parse(&other, "en").text, unchanged, "{other}");
    }
}

#[test]
fn repeated_panels_do_not_identify_which_quote_won() {
    let html = page(false);
    let archive = html
        .split_once("</section>")
        .unwrap()
        .0
        .replace("5,678", "99,999");
    let current = html.split_once("</h1>").unwrap().1;
    let duplicate = format!("{archive}</section></div>{current}");
    assert_eq!(
        parse(&duplicate, "en").text,
        format!("{LEAD}\n\n{HEADING}\n\n{END}")
    );
}
