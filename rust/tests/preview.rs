use emalpha_newspaper::parse;
#[test]
fn public_preview_before_subscription_offers() {
    let lead = "The board voted on Monday to build a new library in the heart of town.";
    let offer = "Read all our latest stories from the archive with an annual subscription.";
    for name in ["news-paywall__offers", "ui-paywall_paidOffer"] {
        let html=format!("<article><p>{lead}</p><div class='{name}'><p>{offer}</p><p>{offer}</p><p>{offer}</p></div><p hidden>Private text</p></article>");
        assert_eq!(parse(&html, "en").text, lead);
    }
}
#[test]
fn members_only_notice_and_login_are_not_story_text() {
    let lead="The government will spend an additional billion dollars on the project in the coming year.";
    let html=format!("<main><div>{lead}</div><div><p>この記事の続きは会員限定です。</p><a href='/login'>ログインして続きを読む</a><p>The digital edition includes every issue of the magazine for the previous year.</p></div></main>");
    assert_eq!(parse(&html, "en").text, lead);
}

#[test]
fn article_subtitles_before_prose() {
    let lead = "New funds will support local students in rural districts next year";
    let body="The government will spend an additional billion dollars on the project in the coming year.";
    for intro in [
        format!("<p class='noticia_subtitulo'>{lead}</p>"),
        format!("<header><div class='story__excerpt'>{lead}</div></header>"),
    ] {
        let html =
            format!("<article>{intro}<section><p>{body}</p><p>{body}</p></section></article>");
        assert_eq!(
            parse(&html, "en").text,
            format!("{lead}\n\n{body}\n\n{body}")
        );
    }
}

#[test]
fn excerpt_that_repeats_the_opening_is_not_a_second_lead() {
    let a = "The central bank cut its benchmark rate for the first time in over three years.";
    let b = "The new rates will go into effect on the first working day of the next quarter.";
    let combined = format!("{a} The new rates will…");
    for excerpt in [
        &combined,
        a,
        "The central bank cut its benchmark rate for the first time…",
    ] {
        let html=format!("<article><header><p class='post__excerpt'>{excerpt}</p></header><section><p>{a}</p><p>{b}</p></section></article>");
        assert_eq!(parse(&html, "en").text, format!("{a}\n\n{b}"));
    }
}

#[test]
fn visible_continuation_in_a_sibling_text_block_survives_a_preview_cutoff() {
    let a="中央銀行の元総裁が記者の取材に応じた。食品の消費税減税により、消費が刺激されてかえってインフレが加速する恐れがあると表明した。金利引き上げの可能性についても説明した。";
    let b="食品の消費税率を１％に引き下げると消費が増えると指摘した。政府は代替増税をすべきだが、対策が示されなければ...";
    let html=format!("<main><div class='copy'>{a}</div><div class='copy'>{b}</div><div class='copy' hidden>{a}</div></main>");
    assert_eq!(parse(&html, "ja").text, format!("{a}\n\n{b}"));
}
