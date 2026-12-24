use emalpha_newspaper::parse;

#[test]
fn page_form_without_controls_can_wrap_a_story() {
    let first = "The library has reopened for the first time in three years after repairs were completed on the upper floors.";
    let last = "The new reading room will be available to the public in the afternoon after volunteers have unpacked the books.";
    let page = format!("<body><form method=get><div><h1>The library reopens</h1><p>{first}</p><p hidden>Unpublished draft.</p><p>{last}</p></div></form></body>");
    for variant in [page.clone(), page.replace("get", "post")] {
        assert_eq!(parse(&variant, "en").text, format!("{first}\n\n{last}"));
    }
    for inserted in [
        "<input type=email>",
        "<div><select></select></div>",
        "<textarea></textarea>",
        "<button>Sign up</button>",
        "<div class=paywall></div>",
    ] {
        assert!(
            parse(
                &page.replace("</form>", &format!("{inserted}</form>")),
                "en"
            )
            .text
            .is_empty(),
            "{inserted}"
        );
    }
    for variant in [
        page.replace("h1", "h2"),
        page.replace("<form", "<form hidden"),
        page.replace(last, first),
        page.replace("<body>", "<aside>"),
    ] {
        assert!(parse(&variant, "en").text.is_empty());
    }
}
