use emalpha_newspaper::parse;

#[test]
fn offer_list_retains_plan_details_and_tour_ratings_only_in_context() {
    let intro = "The guide compares tours and mobile plans for families visiting the region.";
    let end = "The operator confirms each departure at least one week before the scheduled date.";
    let ticket = "👉動物園門票｜冬季體驗 1500起";
    let plan = "📶 行動上網｜電信甲／電信乙 不限流量👉立即預訂";
    let tour = "👉近郊一日遊｜湖畔導覽、觀景台｜市區出發";
    let rating = "逾3,500人好評推薦！立即預訂";
    let html = format!(
        "<article><p>{intro}</p>
        <p><a>📺 影音平台｜包月隨選影片👉立即訂閱</a></p>
        <p><a>{ticket}</a></p><p><a>立即訂票！</a></p><p><a>{plan}</a></p>
        <p><a>{tour}</a></p><p><a>{rating}</a></p>
        <p><a>點此訂閱影音平台</a></p><p>{end}</p></article>"
    );
    assert_eq!(
        parse(&html, "en").text,
        [intro, ticket, plan, tour, rating, end].join("\n\n")
    );
}

#[test]
fn fully_linked_offers_keep_prices_but_skip_navigation() {
    let intro =
        "The travel guide lists the discounts available to families during the winter holidays.";
    let end = "The quoted rates are available only for travel before the end of the year.";
    let offers = [
        "冬季住宿｜京都飯店25折起👉立即預訂",
        "週末限定｜+12元送入場券｜預訂",
        "晚鳥優惠$10,888起！查詢日期",
        "票價最低3.5折！立即購買",
    ];
    let links = offers
        .iter()
        .map(|s| format!("<p><a href='/book' target='_blank'>{s}<span class='sr-only'>（另開新視窗）</span></a></p>"))
        .collect::<String>();
    let html = format!(
        "<article><p>{intro}</p>{links}
        <p><a>熱門行程｜立即訂票</a></p>
        <p><a>相關報導｜房價突破$10,000</a></p>
        <p><a>近8,000人好評推薦！點我訂行程</a></p>
        <nav><p><a>優惠$999起！訂閱</a></p></nav>
        <p>{end}</p></article>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{intro}\n\n{}\n\n{end}", offers.join("\n\n"))
    );
}
