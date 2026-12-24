use emalpha_newspaper::parse;

#[test]
fn numbered_pages_share_their_story() {
    let first = "The city will open two hundred new homes for applicants in June.";
    let last = "The rents will start at one thousand dollars per month for eligible families.";
    let html = format!("<div data-has-any-content-steps='False'><div class='topDetail'><div class='pagedItems' data-index='1'><div class='newsDetailText'><div class='newsBox'><p>{first}</p></div></div></div></div><div class='topDetail'><div class='pagedItems' data-index='2'><div class='newsDetailText'><div class='newsBox'><p>{last}</p><div class='application-widget'><p>Download our new app today for exclusive access to our content.</p></div></div></div></div></div></div>");
    assert_eq!(parse(&html, "en").text, format!("{first}\n\n{last}"));
}

#[test]
fn editor_keeps_term_and_members() {
    let lead = "وافقت الجمعية العامة في اجتماعها على انتخاب أعضاء مجلس الإدارة للدورة التي تبدأ في 14 نوفمبر 2026 وتنتهي في 13 نوفمبر 2029.";
    let members = (1..=12)
        .map(|index| format!("عمر بن عبدالله بن علي بن محمد - غير تنفيذي رقم {index}."))
        .collect::<Vec<_>>()
        .join("<br>");
    let html = format!("<div class='ck-editor article'><p class='ckeCaption'>برج المصرف</p><hr>
        <div><span>{lead}</span></div><div><br><strong>وقال المصرف في بيان له على تداول، إن الأعضاء هم:</strong></div>
        <div><br><span>{members}</span></div></div>");
    let body = parse(&html, "ar").text;
    assert!(body.contains(lead) && body.contains("رقم 12."), "{body}");
}
