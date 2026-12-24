use emalpha_newspaper::parse;

#[test]
fn keeps_the_year_in_order_across_editorial_columns() {
    let mut page = String::from("<h1>Regional projects through the year</h1>");
    for (month, number) in [("January", "four"), ("February", "two"), ("March", "three")] {
        page.push_str(&format!("<section><div><div class='report-block'><h4>{month}</h4><p>The council has approved funding for {number} local school projects to reopen after repairs following the floods.</p><p>The plan was announced in {month} and will require the support of local residents and businesses.</p></div></div></section>"));
    }
    page.push_str("<div class='report-block'><h4>Newsletter</h4><p>Sign up for our newsletters to receive updates from our company and all our advertisers.</p></div>");
    let text = parse(&page, "en").text;
    assert!(
        text.contains("four local school")
            && text.contains("two local school")
            && text.contains("three local school"),
        "{text}"
    );
    assert!(!text.contains("advertisers"));
}

#[test]
fn keep_the_author_biography_out_of_the_story() {
    let lead="The regional transport board approved new service on the main route from the city to the airport.";
    let end =
        "The trains will run every ten minutes during the week and every half hour on Sunday.";
    let bio="The reporter was born in Scotland and worked for several national newspapers before moving to London.";
    let page=format!("<article><p>{lead}</p><p>{end}</p><div class='author__bio-wrapper'><div class='author__biography'><p>{bio}</p><p>In his free time he enjoys cooking and hiking with friends in the countryside.</p></div></div></article>");
    let v = parse(&page, "en");
    assert!(
        v.text.contains(lead) && v.text.contains(end) && !v.text.contains("Scotland"),
        "{}",
        v.text
    );
    assert!(parse(
        &format!("<article><p>{bio}</p><p>{end}</p></article>"),
        "en"
    )
    .text
    .contains("Scotland"));
}

#[test]
fn duplicated_newsletter_prompt_is_not_reporting() {
    let story = "Local newspapers have launched a campaign to provide free newsletters to schools in the region.";
    let pitch = "Join more than 30,000 subscribers and get the latest financial news delivered to your inbox.";
    let page = format!("<article><p>{story}</p><div><h2>Sign up for our free newsletter</h2><p class='copy-desktop'>{pitch}</p><p class='copy-mobile'>{pitch}</p></div></article>");
    assert_eq!(parse(&page, "en").text, story);
}
