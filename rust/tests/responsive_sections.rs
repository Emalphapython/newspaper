use emalpha_newspaper::parse;

const INTRO: [&str; 3] = [
    "ธนาคารเปิดเผยว่ามาตรฐานด้านสิ่งแวดล้อมใหม่จะใช้กับผู้ส่งออกทุกกลุ่มตั้งแต่ปีหน้า โดยจะคำนึงถึงผลกระทบต่อผู้ประกอบการรายเล็ก",
    "ผู้วิจัยสำรวจบริษัทขนส่งสินค้าเก้าร้อยแห่ง พบว่าร้อยละสามสิบเจ็ดได้ยื่นคำขอยกเว้นแล้ว เนื่องจากต้นทุนที่เกี่ยวข้องเพิ่มสูงขึ้น",
    "เจ้าหน้าที่กล่าวว่ามาตรการใหม่จะมีผลในฤดูร้อนหน้า โดยบริษัทขนาดเล็กอาจได้รับการสนับสนุนจากรัฐบาลเพื่อปรับปรุงการผลิต",
];
const FOLLOW: &str = "นอกจากนี้ผู้ส่งออกหนึ่งในสี่รายกล่าวว่ารัฐบาลควรช่วยรับผิดชอบค่าใช้จ่ายเพื่อให้เป็นไปตามมาตรฐานใหม่ ซึ่งจะเพิ่มโอกาสแข่งขันในตลาดโลก";
const OFFER: &str = "Sign up for the latest news and exclusive offers from our affiliates and other industry partners.";

fn layout(intro: &[&str], last: &str, n: usize) -> (String, String) {
    let lead = intro
        .iter()
        .map(|t| format!("<p>{t}</p><p><br></p>"))
        .collect::<String>();
    let lines = (1..=n).map(|i| format!("{last} {i}.")).collect::<Vec<_>>();
    let tail = lines
        .iter()
        .map(|s| format!("<p>{s}</p>"))
        .collect::<String>();
    let title = "New environmental standards affect exporters";
    let h = format!(
        "<title>{title}</title><main><article><h1>{title}</h1><div>
       <div class='opening max-md:hidden'>{lead}</div>
       <div><p>{OFFER}</p></div>
       <div class='opening md:hidden'>{lead}</div>
       <div class='column'><img src='hero'>{tail}</div>
       </div></article></main>"
    );
    (
        h,
        format!("{}\n\n{}", intro.join("\n\n"), lines.join("\n\n")),
    )
}

#[test]
fn use_one_visible_opening_and_the_whole_report() {
    for n in [3, 10] {
        let (page, expected) = layout(&INTRO, FOLLOW, n);
        for h in [page.clone(), page.replace("md:hidden", "tablet:hidden")] {
            assert_eq!(parse(&h, "th").text, expected);
        }
    }
}

#[test]
fn keep_english_opening_once_even_when_the_parent_wins() {
    let intro = [
        "The new rules for freight companies will apply in every region, according to a report from the central bank.",
        "A survey of nine hundred companies found more than one in three had already applied for an exemption.",
    ];
    let (page, expected) = layout(
        &intro,
        "The following district published its implementation plan for next year.",
        8,
    );
    assert_eq!(parse(&page, "en").text, expected);
}

#[test]
fn do_not_attach_unverified_or_separate_regions() {
    let (h, _) = layout(&INTRO, FOLLOW, 15);
    let tail = (1..=15)
        .map(|i| format!("{FOLLOW} {i}."))
        .collect::<Vec<_>>()
        .join("\n\n");
    for html in [
        h.replace("md:hidden", "normal"),
        h.replace("max-md:", "max-lg:"),
        h.replacen(
            INTRO[0],
            "A different story appears in the desktop region.",
            1,
        ),
        h.replace("class='opening md:", "data-url='/other' class='opening md:"),
        h.replace("class='opening md:", "hidden class='opening md:"),
        h.replace(
            "class='opening md:",
            "data-private='true' class='opening md:",
        ),
        h.replace("class='opening md:", "class='opening paid md:"),
        h.replace("class='column'", "data-article-id='2' class='column'"),
        h.replace(
            "<div class='column'",
            "<h2>Another story</h2><div class='column'",
        ),
        h.replace(INTRO[0], &format!("<a href='/product'>{}</a>", INTRO[0])),
        h.replace("<p><br></p>", "<p hidden>Hidden prices</p>"),
        h.replace("<p><br></p>", "<p data-private='true'>Private note.</p>"),
    ] {
        assert_eq!(parse(&html, "th").text, tail);
    }
}

#[test]
fn a_repeated_prefix_in_the_shared_part_is_not_a_third_copy() {
    let (page, expected) = layout(&INTRO, FOLLOW, 4);
    for from in 0..INTRO.len() {
        let overlap = INTRO[from..]
            .iter()
            .map(|v| format!("<p>{v}</p>"))
            .collect::<String>();
        assert_eq!(
            parse(&page.replace("<img src='hero'>", &overlap), "th").text,
            expected
        );
    }
}

#[test]
fn a_label_before_related_links_is_not_a_third_section() {
    let (page, expected) = layout(&INTRO, FOLLOW, 10);
    for label in ["Tags", "แท็กบทความ"] {
        let links = format!(
            "<div><p>{label}</p><a href='/trade'>Commerce</a><a href='/oil'>Energy</a></div>"
        );
        let html = page.replace("</div></article>", &format!("{links}</div></article>"));
        assert_eq!(parse(&html, "th").text, expected);
    }
}

#[test]
fn do_not_discard_extra_sections_when_the_page_has_more_than_two_parts() {
    let (page,_) = layout(&[
         "Companies are preparing for the introduction of new greenhouse gas standards for exports.",
         "A survey found that one third had already applied for an exemption from the new standards.",
        ], "The following district published its implementation plan for next year.", 3);
    let closing =
        "The ministry clarified on Monday that grants would cover two thirds of the initial cost.";
    let deadline =
        "Applications for funding are due by the end of October under the new regulations.";
    let extra = format!("<div><p>{closing}</p><p>{deadline}</p></div>");
    for h in [
        page.replace(&format!("<div><p>{OFFER}</p></div>"), &extra),
        page.replace("</div></article>", &format!("{extra}</div></article>")),
        page.replace(
            "</div></article>",
            &format!("<p>{closing}</p><p>{deadline}</p></div></article>"),
        ),
    ] {
        let body = parse(&h, "en").text;
        assert!(body.contains(closing) && body.contains(deadline));
    }
}
