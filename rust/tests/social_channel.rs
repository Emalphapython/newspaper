use emalpha_newspaper::parse;

#[test]
fn channel_invitation_is_not_a_story_segment() {
    let lead = "The city has opened a new public channel for the residents of the district.";
    let second = "The channel will provide information on the work of the council every week.";
    let link = "https://www.whatsapp.com/channel/example";
    let html = format!(
        "<meta property='og:type' content='article'><article><h1>City updates</h1>
        <article class='copy'><p>{lead}</p><p>{second}</p></article>
        <article class='copy'><p><a href='{link}'><strong>JOIN US ON WHATSAPP</strong></a></p>
        <p>Stay ahead of the story and join our WhatsApp channel today.</p>
        <p>Our channel is the fastest way to stay connected with the stories that matter most.</p>
        <p>Just click <strong><a href='{link}'>Follow</a></strong>.</p></article></article>"
    );
    assert_eq!(parse(&html, "en").text, format!("{lead}\n\n{second}"));
}

#[test]
fn related_links_and_invites_are_not_news() {
    let a = "The council will publish all minutes of future meetings within two working days.";
    let b = "The public can use these records to find out how members voted on proposals.";
    let html=format!("<article><p>{a}</p><p><strong>ALSO READ: </strong><strong><a href='/elsewhere'>Other business from last week's meeting at the city hall.</a></strong></p><p><strong>RELATED:</strong></p><p>{b}</p></article>");
    assert_eq!(parse(&html, "en").text, format!("{a}\n\n{b}"));
}

#[test]
fn embedded_invitation_keeps_the_reporting_in_the_same_segment() {
    let a = "The city has opened a new public channel for the residents of the district.";
    let b =
        "It publishes weekly reports from every school in the country on the first working day.";
    let html=format!("<article><p>{a}</p><p>{b}</p><p><a href='/updates'>JOIN US FOR UPDATES</a></p><p>Never miss any of the latest news from your favourite channel in this city.</p><p>Click <a href='/updates'>Follow</a>.</p><p></p></article>");
    assert_eq!(parse(&html, "en").text, format!("{a}\n\n{b}"));
}

#[test]
fn malformed_empty_formatting_in_a_channel_invitation() {
    let a = "The city has opened a new public channel for the residents of the district.";
    let b =
        "It publishes weekly reports from every school in the country on the first working day.";
    let html=format!("<article><p>{a}</p><p>{b}</p><p><a href='/updates'>JOIN US FOR UPDATES</a></p><p>Never miss any of the latest news from your favourite channel in this city.</p><p><strong><a></p> <p>Click <strong><a href='/updates'>Follow</a></strong>.</p></article>");
    assert_eq!(parse(&html, "en").text, format!("{a}\n\n{b}"));
}
