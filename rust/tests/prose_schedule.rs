use emalpha_newspaper::parse;

const LEAD: &str =
    "The council will distribute food to local families in the town square on the following dates:";
const AD:&str = "The organizations in the area are invited to sign up for an account and list their businesses for free.";

#[test]
fn prose_split_by_slot() {
    let html=format!("<article><h1>Winter food drive</h1><div><div class='prose before-ad'><p>{LEAD}</p></div><div class='ad-slot'><p>{AD}</p></div><div class='prose after-ad'><p>The first event will take place at the church on the east side of town.</p></div></div></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!(
            "{LEAD}\n\nThe first event will take place at the church on the east side of town."
        )
    );
}
#[test]
fn description_confirms_schedule() {
    let html=format!("<meta property='og:description' content='{LEAD} December 19…'><h1>Winter food drive</h1><div class='prose prose-lg'><p>{LEAD}</p><ul><li><p>December 19, Town Hall</p></li><li><p>December 20, City Park</p></li></ul></div><section><p>{AD}</p><p>{AD}</p></section>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{LEAD}\n\nDecember 19, Town Hall\n\nDecember 20, City Park")
    );
}
