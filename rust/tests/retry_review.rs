use emalpha_newspaper::parse;

#[test]
fn interstitials_leave_retry_available() {
    for message in [
        "Access denied",
        "Get unlimited access to articles from Reuters and every other news source on TradingView.",
        "Subscribe to unlock this article.",
        "Please complete the security check.",
        "This page is temporarily unavailable.",
        "This article has expired.",
        "Checking your browser<br>This is a one-time security check.",
        "Please solve this CAPTCHA in order to be granted access to the site example.org",
        "Our systems have detected unusual traffic from your computer network. This page checks to see if it's really you sending the requests, and not a robot.",
        "Click here if you are not automatically redirected after 5 seconds.",
        "Accept cookies to continue.",
        "Please accept cookies to continue.",
        "Please enable cookies.",
        "Please enable cookies to continue.",
        "Accept cookies to continue!",
        "Please accept cookies to continue reading.",
        "Enable JavaScript and cookies to continue.",
        "Verifying that you are not a robot...",
        "Checking your browser before accessing the website.",
        "IE 11 is not supported. For an optimal experience visit our site on another browser.",
        "正在进行安全检测...<br>系统正在检测当前网络环境，请耐心等待",
        "请遵守《互联网电子公告服务管理规定》及其他法律法规。<br>评论内容只代表网友个人观点，与本网站立场无关。",
        "Aby czytać nasze artykuły wyłącz AdBlocka/uBlocka lub dodaj wyjątek dla naszej domeny.",
        "Unduh Kompas.com App untuk berita terkini, akurat, dan tepercaya setiap saat",
    ] {
        let page = format!("<article><p>{message}</p></article>");
        for lang in ["en", ""] {
            assert!(parse(&page, lang).text.is_empty(), "{message}");
        }
    }
}

#[test]
fn challenge_words_do_not_suppress_reporting() {
    let news = "Access denied. The judge denied access to the files on Friday after a hearing.";
    let page = format!("<title>Access Denied</title><article><p>{news}</p></article>");
    assert_eq!(parse(&page, "en").text, news);
    let article = "IE 11 is not supported. For an optimal experience visit our site on another browser. The warning appeared on all council sites after the update.";
    assert_eq!(
        parse(&format!("<article><p>{article}</p></article>"), "en").text,
        article
    );
}

#[test]
fn preferred_source_widget_is_not_a_story() {
    for call in [
        "Add The City Times as your preferred source to see more of our stories on Google.",
        "Add Daily News as your preferred source to<br>see more of our stories on Google.",
    ] {
        let page = format!("<div><p>{call}</p></div>");
        assert!(parse(&page, "en").text.is_empty());
        let real = format!("<article><p>{call} The paper announced this change following a dispute with its distributors.</p></article>");
        assert!(parse(&real, "en").text.contains("distributors"));
    }
}

#[test]
fn consent_controls_do_not_supply_a_story() {
    for id in ["accept-cookies", "cookieConsentModal"] {
        let banner = format!("<div id='{id}'><p>The site uses cookies to offer the best experience to the user.</p></div>");
        assert!(parse(&banner, "en").text.is_empty());
        let story = "The mayor said the council would meet in the morning to discuss the issue.";
        let page = format!("{banner}<article><p>{story}</p></article>");
        assert_eq!(parse(&page, "en").text, story);
    }
}

#[test]
fn empty_article_does_not_validate_a_denial() {
    let page = "<title>Access Denied</title><article></article><p>You don't have permission to access this resource on this server.</p>";
    assert!(parse(page, "en").text.is_empty());
}

#[test]
fn headline_excludes_inert_and_hidden_children() {
    let page =
        "<h1>Library <script>console.log(42)</script><span hidden>promo</span>plans approved</h1>";
    assert_eq!(parse(page, "en").title, "Library plans approved");
}

#[test]
fn video_fallback_and_late_title_do_not_replace_article_prose() {
    let news = "The mayor said the council would meet in the morning to discuss the issue.";
    let warning = "To view this video please enable JavaScript, and consider upgrading to a web browser that supports HTML5 video";
    for other in [
        format!("<video><p class=vjs-no-js>{warning}</p></video>"),
        "<title>The weather in the city will be sunny for the next week and the weekend.</title>"
            .to_owned(),
        "<div data-element-id=inline_related_content><p>Related Content</p></div>".to_owned(),
    ] {
        let page = format!("<body><article>{other}<p>{news}</p></article></body>");
        assert_eq!(parse(&page, "en").text, news, "{other}");
    }
}

#[test]
fn publisher_controls_are_not_stories() {
    for class in [
        "tooltip_text",
        "NewsNet_foot_cont",
        "articleCopyright",
        "styles_logoFooterText__123",
    ] {
        let page = format!("<div class='{class}'><p>The publisher reserves all rights to the news on the website.</p></div>");
        assert!(parse(&page, "en").text.is_empty(), "{class}");
    }
}

#[test]
fn loading_screens_and_unrelated_widgets_do_not_end_retries() {
    for message in [
        "লোড হচ্ছে...",
        "Carregando...",
        "Carregando conteúdo",
        "LoadingTruth Report is loading this page.",
    ] {
        let page = format!("<body><article><p>{message}</p></article></body>");
        assert!(parse(&page, "").text.is_empty(), "{message}");
    }
    for class in [
        "headerPatreon",
        "CountryLatestArticles_container__abc",
        "detailsAside",
        "layout_liveblogTimeline__updates",
    ] {
        let page = format!("<section class='{class}'><article><p>The council announced the results of the vote today.</p></article></section>");
        assert!(parse(&page, "en").text.is_empty(), "{class}");
    }
}

#[test]
fn top_news_layout_can_contain_a_full_article() {
    let news = "The council announced the results of the vote today.";
    let page = format!("<section class='section_topnews'><div><article class='news_container'><p>{news}</p></article></div></section>");
    assert_eq!(parse(&page, "en").text, news);
    let recommendations = format!("<section class='section section_topnews'><div class='post_list'><div class='post_item'><div class='post_substr'>{news}</div></div></div></section>");
    assert!(parse(&recommendations, "en").text.is_empty());
}

#[test]
fn standalone_browser_prompts_leave_explicit_and_default_retries_available() {
    for (language, prompt) in [
        ("fr", "Veuillez activer JavaScript pour continuer."),
        ("es", "Por favor, habilita JavaScript para continuar."),
        ("de", "Bitte aktivieren Sie JavaScript, um fortzufahren."),
        ("ja", "JavaScriptを有効にしてください。"),
        ("zh", "请启用JavaScript以继续。"),
        ("pt", "Por favor, ative o JavaScript para continuar."),
        ("en", "We are verifying your browser. Please wait."),
        ("en", "Sorry, this content is unavailable in your region."),
        ("en", "Please verify you are human to continue."),
    ] {
        let page = format!("<article><p>{prompt}</p></article>");
        for lang in [language, ""] {
            assert!(parse(&page, lang).text.is_empty(), "{prompt}");
        }
    }
    let news = "Veuillez activer JavaScript pour continuer. Ce message apparaît sur le site du gouvernement depuis lundi.";
    let page = format!("<article><p>{news}</p></article>");
    assert_eq!(parse(&page, "fr").text, news);
}

#[test]
fn standalone_login_or_script_requests_are_retryable() {
    for prompt in [
        "Please enable JavaScript to continue.",
        "Enable JavaScript to continue",
        "Sign in to continue",
        "Please log in to continue.",
        "Subscribe to read this article",
    ] {
        for lang in ["en", ""] {
            for tag in ["main", "article"] {
                let html = format!("<title>News story</title><{tag}><p>{prompt}</p></{tag}>");
                assert!(parse(&html, lang).text.is_empty(), "{prompt}");
            }
        }
    }
    let report =
        "Sign in to continue voting in the national election, the commission announced today.";
    assert_eq!(
        parse(&format!("<article><p>{report}</p></article>"), "en").text,
        report
    );
}

#[test]
fn external_redirect_dialog_cannot_replace_a_market_bulletin() {
    let notice = r#"<div class="disclaimer"><div title="Leaving this website" id="dialog-modal">
        <p>We cannot take responsibility for information on the site you are about to visit.</p>
        <p>You will be redirected to the new website in five seconds.</p></div></div>"#;
    let bulletin = "The yield on the ten year government bond was 4.53% at the close.";
    let page = format!("<article><div><span>{bulletin}</span></div></article>{notice}");
    assert_eq!(parse(&page, "en").text, bulletin);
    assert!(parse(notice, "en").text.is_empty());
}

#[test]
fn a_breadcrumb_trail_alone_is_not_an_article() {
    let nav = "<article><div><span><strong>You are here: </strong></span><a href='/'>Home page</a> <span>›</span> <a href='/reports'>Local reports</a> <span>›</span> Council meeting schedule</div></article>";
    assert!(parse(nav, "en").text.is_empty());
    let report = "The transport authority announced a new route from Central Station › Market Street › South Park.";
    assert_eq!(
        parse(&format!("<article><p>{report}</p></article>"), "en").text,
        report
    );
}

#[test]
fn bot_warnings_require_a_matching_challenge_title() {
    let warning =
        "...but your activity and behavior on this website made us think that you are a bot.";
    for title in ["Radware Block Page", "Radware Captcha Page"] {
        let page = format!("<title>{title}</title><article><p>{warning}</p></article>");
        assert!(parse(&page, "en").text.is_empty());
    }
    let report = format!("<title>Why bots get blocked</title><article><p>{warning}</p></article>");
    assert!(parse(&report, "en").text.contains(warning));
}

#[test]
fn a_reprint_instruction_and_source_link_alone_are_not_reporting() {
    let notice = "This copy is for your personal, non-commercial use only. Distribution and use of this material are governed by our Subscriber Agreement and by copyright law. For non-personal use or to order multiple copies, please contact Example Media Reprints at 1-800-555-0123 or visit www.example.org.";
    let source = "https://example.org/releases/energy";
    let news = "A court ruled on Friday that the publisher owes two million euros in damages.";
    let read = |text: &str| parse(&format!("<article>{text}</article>"), "en").text;
    for only in [
        format!("<p>{notice}</p>"),
        format!("<p>{notice}</p><p>{source}</p>"),
    ] {
        let result = read(&only);
        assert!(result.is_empty(), "{result}");
    }
    for report in [
        "住民の生活を支えるため、地方議会は水曜日に総額二十億円の補助金を可決した。",
        "當地政府今天公布新的學校建設方案，撥款三千萬元，明年春季正式動工。",
    ] {
        let same_line = format!("<p>{notice}</p><p><a href='{source}'>{source}</a>{report}</p>");
        assert!(read(&same_line).contains(report));
    }
    for paired in [
        format!("<p>{notice}</p><p>{news}</p>"),
        format!("<p>{notice} {news}</p>"),
        format!("<p>{news}</p><p>{notice}</p>"),
        format!("<p>{notice}</p><p>{source} {news}</p>"),
        format!(
            "<p>{}</p>",
            notice.replace(
                "For non-personal use",
                &format!("{news} For non-personal use")
            )
        ),
    ] {
        assert!(read(&paired).contains(news), "{paired}");
    }
}

#[test]
fn a_detached_licensing_panel_cannot_outscore_a_sibling_report() {
    let notice="This copy is for your personal, non-commercial use only. Distribution and use of this material are governed by our Subscriber Agreement and by copyright law. For non-personal use or to order multiple copies, please contact Local Reprints at 1-800-555-0123 or visit www.example.org.";
    let news = "A court ruled on Friday that the publisher owes two million euros in damages.";
    let read = |attr: &str| {
        parse(
            &format!(
                "<article><div><p>{notice}</p></div><div {attr}><p>{news}</p></div></article>"
            ),
            "en",
        )
        .text
    };
    assert!(read("").contains(news));
    for attr in [
        "class=private",
        "data-preview=true",
        "data-status=draft",
        "class=promoted",
        "data-private=true",
    ] {
        let html=format!("<div {attr}><article><div><p>{notice}</p></div><div><p>{news}</p></div></article></div>");
        assert!(!parse(&html, "en").text.contains(news), "{attr}");
    }
    let other = "The baseball team won the local championship after a year of intensive training.";
    let multiple=format!("<article><div><p>{notice}</p></div><div><p>{news}</p></div></article><article><p>{other}</p><p>{other}</p></article>");
    assert!(!parse(&multiple, "en").text.contains(other));
    for attr in [
        "hidden",
        "class='related'",
        "class='sponsored'",
        "class='private'",
        "id='promoted'",
        "class='subscription-only'",
        "data-access='paid'",
        "class='ad-slot'",
    ] {
        assert!(!read(attr).contains(news), "{attr}");
    }
}

#[test]
fn standalone_retry_screens_are_not_reporting() {
    for (lang, message) in [
        ("zh", "正在进行安全检查，请稍候..."),
        ("zh", "正在进行安全检测，请稍候…"),
        ("ko", "Reload to try again, or go back."),
        ("en", "One quick check before we take you through. Complete the security code below to continue."),
        ("zh", "{{editorLabel}}：{{maineditor}} 文字编辑：{{writerName}} 题图来源：{{picSource}}"),
    ] {
        let page = format!("<article><p>{message}</p></article>");
        assert!(parse(&page, lang).text.is_empty(), "{message}");
    }
}

#[test]
fn reporting_about_an_error_or_template_is_preserved() {
    for quote in [
        "Reload to try again, or go back.",
        "正在进行安全检查，请稍候...",
        "{{editorLabel}}: {{name}} {{author}}",
    ] {
        let body = format!(
            "The bank displayed {quote} before it restored service for 27,000 customers on Monday."
        );
        let page = format!("<article><p>{body}</p></article>");
        assert_eq!(parse(&page, "en").text, body);
    }
}

#[test]
fn browser_check_domains_and_bot_instructions_leave_retry_available() {
    for screen in [
        "Checking your browser before accessing daily.example ...",
        "As you were browsing something about your browser made us think you were a bot.<br>You've disabled cookies in your web browser.<br>To regain access, please make sure that cookies and JavaScript are enabled before reloading the page.",
    ] {
        let html = format!("<article><p>{screen}</p></article>");
        assert!(parse(&html, "en").text.is_empty(), "{screen}");
    }
    let text = "Checking your browser before accessing bank accounts can prevent fraud, the regulator said.";
    let html = format!("<article><p>{text}</p></article>");
    assert_eq!(parse(&html, "en").text, text);
}
