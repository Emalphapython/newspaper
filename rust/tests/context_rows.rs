use emalpha_newspaper::parse;
const P: &str =
    "<p>The latest report from the government sets out the spending plans for the year ahead.</p>";
#[test]
fn closing_calendar() {
    let h=format!("<div>{P}<div><p>DATA/EVENTS (GMT)</p></div><div><p>0130 China NBS Manufacturing PMI Nov</p></div><div><p>1300 Germany CPI Prelim YY Nov</p></div><p><a href='more'>More from us</a></p></div>");
    let t = parse(&h, "en").text;
    assert!(t.ends_with("DATA/EVENTS (GMT)\n\n0130 China NBS Manufacturing PMI Nov\n\n1300 Germany CPI Prelim YY Nov"),"{t}");
}
#[test]
fn compact_captions() {
    let caption = "洪經理呼籲股民投票支持公司的分割計畫。";
    let note = "集中销毁的侵权假冒商品涵盖了30个大类200多个品种";
    let h=format!("<div>{P}<div><figure><img alt='{caption}'><figcaption>{caption}</figcaption></figure></div>{P}<p><img src='photo.jpg'></p><p class='pictext'>{note}</p></div>");
    let t = parse(&h, "en").text;
    assert!(t.contains(caption) && t.ends_with(note), "{t}");
}
#[test]
fn segmented_chart() {
    let h=format!("<article>{P}<section aria-labelledby='cut'><h2 id='cut'>Anatomy of a spending cut</h2><input type='radio' id='a' aria-label='Primary expenditure: 6.4 trillion pesos'><input type='radio' id='b' aria-label='Interest expenditure: approximately 3.9 trillion pesos'><div aria-label='Components'><label for='a'>6.4T</label><label for='b'>3.9T</label></div></section>{P}</article>");
    let t = parse(&h, "en").text;
    assert!(
        t.contains("Interest expenditure: approximately 3.9 trillion pesos"),
        "{t}"
    );
    assert!(
        !parse(&h.replace("<label for='b'", "<label hidden for='b'"), "en")
            .text
            .contains("3.9 trillion")
    );
}
#[test]
fn short_photo_note_inside_story() {
    let note = "松原分公司长岭片区联合蓝天救援队开展消防演练。王爱军/供图";
    let h=format!("<div class='article-content'>{P}<div class='img_wrapper'><img src='photo.jpg'></div><div class='pictext'>{note}</div>{P}</div>");
    let t = parse(&h, "zh").text;
    assert!(t.contains(note), "{t}");
    assert!(!parse(&h.replace("<img src='photo.jpg'>", ""), "zh")
        .text
        .contains(note));
}
