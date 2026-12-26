use emalpha_newspaper::parse;

const FIRST: &str = "The city opened a public consultation on the company's plan for a warehouse.";
const LAST: &str = "The council will consider the comments before it decides on the application.";

#[test]
fn exclude_source_prompts_and_linked_read_also_list() {
    let html = format!(
        r#"<article>
        <div class="google-news-wrapper"><p>Add this paper to the list of your preferred sources on Google.</p>
        <a href="https://www.google.com/preferences/source?q=example.org">Add source</a></div>
        <p>{FIRST}</p><p>{LAST}</p>
        <p><strong>Διαβάστε επίσης: </strong></p>
        <p><strong><a href="/story">The city and the region are ready to start a new project this year</a></strong></p>
        <p><strong><a href="/other">The mayor announces plans for the new year<br></a></strong><br></p>
        <div class="google-news flex"><div class="text"><p>Follow our reporting on <a href="https://news.google.com/publications/example">Google News</a> to read the latest developments.</p>
        <p>Find all the latest news from the region and the world here.</p></div></div></article>"#
    );
    assert_eq!(parse(&html, "en").text, format!("{FIRST}\n\n{LAST}"));
}

#[test]
fn exclude_bengali_read_more_but_keep_the_cited_sentence() {
    let html = format!(
        r#"<article><p>{FIRST}</p>
        <p><a href="/other"><span><strong>আরও পড়ুন: ৬০ হাজার কোটি টাকার প্রণোদনায় কমবে মূল্যস্ফীতি: গভর্নর</strong></span></a></p>
        <p>The results are available in <a href="/survey">the survey</a> published on Monday.</p>
        <p>{LAST}</p></article>"#
    );
    assert_eq!(
        parse(&html, "en").text,
        format!(
            "{FIRST}\n\nThe results are available in the survey published on Monday.\n\n{LAST}"
        )
    );
}
