use emalpha_newspaper::{inspect, parse_with_url};

const URL: &str = "https://news.example/business?id=12";
const FIRST: &str = "도시철도 운영사는 다음 달부터 출퇴근 시간에 열차를 여섯 차례 추가로 운행한다고 밝혔다. 이에 따라 승객들의 대기 시간은 평균 이 분 줄어든다.";
const LAST: &str = "시의회는 지난주 회의에서 추가 운행에 필요한 예산을 승인했다. 변경된 운행표는 월요일 오전부터 각 역사에서 확인할 수 있다.";

fn post() -> String {
    format!(
        "<meta property='og:type' content='article'>
         <meta property='og:title' content='도시철도 증편 : 지역 뉴스'>
         <meta property='og:url' content='{URL}'>
         <meta property='og:description' content='{FIRST}{LAST}'>
         <main><div><h1>도시철도 증편</h1></div>
         <div class='prose _comment_body_abc34'><p>{FIRST}</p><p>{LAST}</p></div></main>"
    )
}

#[test]
fn a_public_post_can_share_a_generated_class_with_reader_comments() {
    for class in ["_comment_body_abc34", "comment-body-987"] {
        let page = post()
            .replace("_comment_body_abc34", class)
            .replacen("<p>도시철도", "<p><strong>도시철도</strong>", 1)
            .replace("<p>", "<p><br>")
            .replace(
                "</p></div>",
                "</p><div class='comments'><p>Reader feedback.</p></div></div>",
            )
            + &format!("<div class='_comment_body_user9'><p>{LAST}</p><p>{FIRST}</p></div>");
        assert_eq!(
            parse_with_url(&page, URL, "ko").text,
            format!("{FIRST}\n\n{LAST}")
        );
    }
}

#[test]
fn ambiguous_panels_require_distinct_visible_paragraphs_and_the_right_story() {
    let page = post();
    for bad in [
        page.replace("_comment_body_abc34", "comment-body"),
        page.replace("_comment_body_abc34", "_comment_body_abc34 promo"),
        page.replace("og:description", "description"),
        page.replace(
            "<meta property='og:description'",
            "<body><meta property='og:description'",
        ),
        page.replace(
            "<main>",
            "<meta property='og:description' content='other'><main>",
        ),
        page.replace("content='article'", "content='website'"),
        page.replace("<h1>도시철도 증편", "<h1>다른 기사"),
        page.replace("id=12", "id=13"),
        page.replacen(LAST, "", 1),
        page.replace(LAST, FIRST),
        page.replace("<main>", "<main hidden>"),
        page.replace("class='prose", "data-access='paid' class='prose"),
        page.replacen("<p>", "<p hidden>", 1),
        page.replacen("<p>", "<p data-hidden='true'>", 1),
        page.replacen("<p>", "<p data-private='true'>", 1),
        page.replacen("<p>", "<p data-is-private='true'>", 1),
        page.replacen("<p>", "<p data-auth-required='true'>", 1),
        page.replacen("<p>", "<p data-visibility='private'>", 1),
        page.replacen("<p>", "<p style='opacity:0'>", 1),
        page.replace("<main>", "<main data-requires-login='true'>"),
        page.replace("<main>", "<main data-access-level='paid'>"),
        page.replace("<main>", "<main data-is-public='false'>"),
        page.replace("<main>", "<main data-is-accessible-for-free='false'>"),
        page.replace("<main>", "<main style='content-visibility:hidden'>"),
        format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","isMembersOnly":true}}</script>{page}"#
        ),
        page.replacen("<p>", "<p data-draft='true'>", 1),
        page.replacen("<p>", "<p data-restricted='true'>", 1),
        format!("<meta name='access' content='paid'>{page}"),
        format!(r#"<script type="application/json">{{"isLocked":true}}</script>{page}"#),
        format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":false}}</script>{page}"#
        ),
    ] {
        assert!(parse_with_url(&bad, URL, "ko").text.is_empty(), "{bad}");
    }
}

#[test]
fn explicit_replies_and_unrelated_headings_cannot_confirm_a_post() {
    let page = post();
    for wrapper in [
        "<div class='comment-list'>",
        "<div class='commentList'>",
        "<div class='user-response'>",
        "<div itemtype='https://schema.org/UserComments'>",
        "<div data-post-id='55'>",
        "<div class='reply-thread'>",
        "<div itemtype='https://schema.org/Comment'>",
        "<details>",
        "<article>",
    ] {
        let markup = page.replace("<div class='prose", &format!("{wrapper}<div class='prose"));
        assert!(
            parse_with_url(&markup, URL, "ko").text.is_empty(),
            "{wrapper}"
        );
    }
    for bad in [
        page.replace("_comment_body_abc34", "comment-body-text"),
        page.replace("class='prose", "itemprop='comment' class='prose"),
        page.replace("class='prose", "data-comment-id='34' class='prose"),
        page.replace("class='prose", "data-reply-id='34' class='prose"),
        page.replace("class='prose", "data-article-id='34' class='prose"),
        page.replace("<p>", "<p><a href='/unrelated'>")
            .replace("</p>", "</a></p>"),
        page.replace(
            "<div class='prose",
            "<p>This post does not exist.</p><div class='prose",
        ),
        page.replace("<div><h1>", "<div hidden><h1>"),
        page.replace("<div><h1>", "<div><h1><span hidden>"),
        page.replace("<div><h1>", "<div><h1><a href='/other'>"),
        page.replace("</h1>", "</h1><h1>Letters</h1>"),
        page.replace(
            "<div class='prose",
            "<p>This post does not exist.</p><div class='comments-list'><div class='prose",
        ),
        page.replace(
            "<main>",
            "<link rel='canonical' href='https://news.example/business?id=22'><main>",
        ),
        page.replace("도시철도 증편 : 지역 뉴스", "News - Funding")
            .replace("도시철도 증편", "News"),
    ] {
        assert!(parse_with_url(&bad, URL, "ko").text.is_empty(), "{bad}");
    }
}

#[test]
fn preserve_links_and_paragraphs_when_the_same_post_has_a_canonical_alias() {
    let page = post()
        .replace("id=12", "id=12&amp;mode=view")
        .replace("<main>", "<link rel='canonical' href='https://news.example/business/?mode=view&amp;id=12'><main>")
        .replace("<p>도시철도", "<blockquote><p><a href='/source'>도시철도</a>")
        .replace("</p></div>", "</p></blockquote></div>");
    let url = "https://news.example/business?id=12&mode=view";
    assert_eq!(
        parse_with_url(&page, url, "ko").text,
        format!("{FIRST}\n\n{LAST}")
    );
    let changed = page.replace("mode=view&amp;id=12", "mode=view&amp;id=13");
    assert!(parse_with_url(&changed, url, "ko").text.is_empty());
}

#[test]
fn nested_notices_and_quoted_link_lists_are_not_originating_posts() {
    let page = post();
    let me = page.replace(
        "도시철도 증편</h1>",
        &format!("<a href='{URL}'>도시철도 증편</a></h1>"),
    );
    assert_eq!(
        parse_with_url(&me, URL, "ko").text,
        format!("{FIRST}\n\n{LAST}")
    );
    for bad in [
        page.replace("<div class='prose", "<p><strong>This post does not exist.</strong></p><div class='prose"),
        page.replace("<div class='prose", "<span>This post does not exist.</span><div class='prose"),
        page.replace(&format!("<p>{FIRST}</p><p>{LAST}</p>"), &format!("<blockquote><p><a href='/a'>{FIRST}</a></p><p><a href='/b'>{LAST}</a></p><p>Source</p></blockquote>"))
            .replace(&format!("{LAST}'>"), &format!("{LAST}Source'>")),
    ] {
        assert!(parse_with_url(&bad, URL, "ko").text.is_empty());
    }
}

#[test]
fn line_breaks_preserve_words_and_repeated_query_keys_preserve_order() {
    let page = post()
        .replace("id=12", "id=12&amp;id=34")
        .replace("<p>도시철도 운영사", "<p>도시철도<br>운영사");
    let url = "https://news.example/business?id=12&id=34";
    assert_eq!(
        parse_with_url(&page, url, "ko").text,
        format!("{FIRST}\n\n{LAST}")
    );
    let changed = page.replace(
        "<main>",
        "<link rel='canonical' href='https://news.example/business/?id=34&amp;id=12'><main>",
    );
    assert!(parse_with_url(&changed, url, "ko").text.is_empty());
}

#[test]
fn missing_post_and_empty_reply_notices_leave_the_retry_available() {
    let api = "<link rel='alternate' type='application/json' href='/wp-json/wp/v2/posts/12'>";
    for message in [
        "존재 하지 않는 게시물 입니다.",
        "존재하지 않는 게시물입니다.",
        "해당 게시물에 댓글이 없습니다.",
        "This post does not exist.",
        "この投稿は存在しません。",
    ] {
        let panel = format!("<div class='permission_error'><p>{message}</p></div>");
        let result = inspect(&format!("{api}<main>{panel}</main>"), URL, "en");
        assert!(result.article.text.is_empty(), "{message}");
        assert_eq!(
            result.links,
            ["https://news.example/wp-json/wp/v2/posts/12"]
        );
        let body = format!("<article><p>{FIRST}</p><p>{LAST}</p></article>");
        let actual = parse_with_url(&format!("{panel}{body}"), URL, "ko");
        assert!(actual.text.contains(FIRST) && actual.text.contains(LAST));
        let quote =
            format!("The site displayed “{message}” after the council released the report.");
        assert_eq!(
            parse_with_url(&format!("<article><p>{quote}</p></article>"), URL, "en").text,
            quote
        );
    }
}
