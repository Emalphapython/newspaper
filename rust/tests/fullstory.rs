use emalpha_newspaper::parse;

#[test]
fn keeps_separate_sections_of_one_named_article_body() {
    let lead = "The board voted to approve plans for the new library on Monday, after hearing from the people who live in the city.";
    let end = "The library will open its doors to the public in the spring.";
    let html = format!(
        "<article id='article-body'>\
         <div><div><div><p>{lead}</p></div></div></div>\
         <form><p>Sign up for the latest news in your inbox today.</p></form>\
         <p><a href='/offer'>Click here to buy your copy of our special edition.</a></p>\
         <article><p>The team trained for the next match in the city on Monday.</p></article>\
         <div><div><div><p>{end}</p></div></div></div></article>"
    );
    assert_eq!(parse(&html, "en").text, format!("{lead}\n\n{end}"));
}
