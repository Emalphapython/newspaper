//! Scan literal layout hints once. The DOM still determines whether the
//! matching text is part of the story, an ad, or a restricted element.
use aho_corasick::{AhoCorasick, AhoCorasickKind};
use std::sync::LazyLock;

// Alternatives that always trigger the same rule share a flag. Keep
// independent flags for literals also used in more specific conditions.
macro_rules! layout_markers {
    ($($field:ident: $($literal:literal)|+,)+) => {
        const GROUPS: &[&[&str]] = &[$(&[$($literal,)+],)+];
        pub(super) struct Markers { $(pub(super) $field: bool,)+ }

        impl Markers {
            pub(super) fn scan(html: &str) -> Self {
                static INDEX: LazyLock<(AhoCorasick, Vec<usize>)> = LazyLock::new(|| {
                    let groups = GROUPS.iter().enumerate()
                        .flat_map(|(id, literals)| std::iter::repeat_n(id, literals.len()))
                        .collect();
                    let matcher = AhoCorasick::builder()
                        .kind(Some(AhoCorasickKind::DFA))
                        .build(GROUPS.iter().copied().flatten())
                        .expect("fixed layout markers must compile");
                    (matcher, groups)
                });
                let (matcher, groups) = &*INDEX;
                let mut found = [false; GROUPS.len()];
                // Overlapping matches can trigger different rules, e.g. "figcaption" and "<figcaption".
                for hit in matcher.find_overlapping_iter(html) {
                    found[groups[hit.pattern().as_usize()]] = true;
                }
                let [$($field,)+] = found;
                Self { $($field,)+ }
            }
        }

        #[test]
        fn marker_scan_matches_independent_literal_searches() {
            let literals = GROUPS.iter().flat_map(|group| group.iter().copied());
            for html in literals.chain(["", "<figure><figcaption>", "ARTICLEBODY", "article-body mt-6"]) {
                let hits = Markers::scan(html);
                let actual = [$(hits.$field,)+];
                for (group, hit) in GROUPS.iter().zip(actual) {
                    assert_eq!(group.iter().any(|s| html.contains(s)), hit, "{group:?} in {html:?}");
                }
            }
        }
    };
}

layout_markers! {
    time_element: "<time" | "<Time" | "<TIME",
    publication: "article:published_time" | "datePublished",
    visibility: "visibility" | "VISIBILITY" | "Visibility",
    v_slot_article_text: "v-slot:article-text",
    ng_state: "ng-state",
    article_teaser: "article-teaser",
    register_login_info: "register-login-info",
    article_body: "articleBody",
    figcaption: "figcaption",
    caption: "__caption",
    encoded_newlines: "&#xA;&#xA;",
    react_stream: "$RC(\"B:" | "$RR(\"B:",
    video_object: "VideoObject",
    is_accessible_for_free: "isAccessibleForFree",
    page_1: "?page=1",
    data_page: "data-page=",
    n_details: "n_details",
    article: ":article=",
    next_data: "__NEXT_DATA__",
    related_events: "\"relatedEvents\"",
    ds_article_lead: "ds-article-lead",
    ads_branding: "ads-branding",
    ad_columns: "vertical-ad-con" | "horizontal-ad-con",
    post_body: "post-body",
    comment_body: "comment_body_" | "comment-body-",
    company_about_company_about_container: "CompanyAbout_company_about_container__",
    inert: "inert",
    data_story_source: "data-story-source",
    fusion_global_content: "Fusion.globalContent=",
    article_wrap: "articleWrap",
    foot_intro: "footIntro",
    public_lead: "non-paywall" | "guestNotice" | "newsBox" | "contentPremium"
        | "-trackable=" | "data-nosnippet",
    login: "/login/",
    id_entry: "id=\"entry\"",
    noscript: "<noscript",
    preview_sections: "article-details-text" | "paragraph-indent" | "hasCaption",
    summary: "summary",
    paywall_preview: "-paywall-preview",
    paywalled_content: "paywalled-content",
    disclosure_title: "disclosure-title",
    popup: "-popup",
    article_free: "articleFree",
    click_handler: ".onclick",
    transcrip: "transcrip",
    aria_controls: "aria-controls",
    editorial_context: "resume_article" | "article-heading" | "gallery-image__text"
        | "article-abstract" | "article-descr" | "post-lead" | "post-detail-sapo"
        | "article__sapo" | "postLead" | "listicle-intro" | "picture-title"
        | "class=\"lead\"" | "class='lead'" | "<h2 itemprop=" | "<h2 itemProp=",
    shortdescription: "_shortdescription",
    figcaption_tag: "<figcaption",
    image_caption: "fr-img-caption" | "ImageCaption",
    editorial_photos: "pCaption" | "caption-img" | "article-img-caption-wrap" | "artimgwrp"
        | "art_video_caption" | "article-image-caption" | "img-detail-desk"
        | "_postMainImageCaption" | "__legenda" | "head_img-info" | "carousel__slide",
    editorial_panels: "c-bullets" | "keypoint-content" | "<summary",
    ticker_list: "ticker__list",
    post_content: "post-content",
    visitor_txt: "visitor__txt",
    article_body_text: "article-body__text",
    article_chapo: "Article-chapo",
    card_body: "Card-body",
    data_pasar_table: "data-pasar__table",
    paywall: "paywall",
    story_focus: "data-ga-body" | "chartanalyse" | "kotegTitle" | "video-abstract" | "articleView",
    article_end: "</article>" | "</ARTICLE>",
    writer_bio: "author-bio-text" | "author__bio-text" | "author-biography",
    photostory_view: "photostory-view",
    article_data_table: "article-data-table",
    custom_excerpt: "custom-excerpt",
    c_collapse_content: "c-collapse__content",
    c_expandable: "c-expandable",
    o_lt_show_main: "o-lt-show__main",
    post_excerpt: "post-excerpt",
    register_login: "register-login",
    header_style_display_contents: r#"<header style="display:contents">"#,
    paragraph_wrapper_end: "</p></div></div><div class=",
    login_signage: "login-signage",
    weather_widget: "weather-widget",
    article_header_excerpt: "article-header__excerpt",
    breach_wall_wrapper: "BreachWallWrapper",
    ck_content: "ck-content",
    article_content: "article-content",
    markdown: "markdown",
    first_element: "first-element",
    text_paragraph: "text-paragraph",
    sticky_post: "sticky-post",
    editorial_insets: "inline-media" | "data-embed-button" | "text-module",
    data_glossary_root: "data-glossary-root",
    article_gallery: "article-gallery",
    gallery_captions: "gallery-item__content" | "caption-img-detail"
        | "news-detail-caption",
    metadata_container: "metadata__container",
    modal_body: "modal-body",
    guide_grid: "class=\"grid\"" | "class='grid'",
    elementor_widget_theme_post_content: "elementor-widget-theme-post-content",
    ul_dir: "<ul dir=",
    table: "<table",
    article_details: "（作者為" | "（文章来源：" | "(사진=" | "Read the original article" | ": <a "
        | ">Footnotes<" | "Zdroj:" | "Original report at " | "Πηγή " | "tm-tts-content"
        | "<sup>Fuente: " | "<em>With inputs from " | "<p>SOURCE " | "<strong>Πηγή:"
        | "<b><i>" | r#"class="paragraph"><b>"# | "Fuente: <strong>" | "記事ソース："
        | "author-section" | "Affiliate-Links" | "data-story-text" | "Source:</strong>"
        | "media-photo-credit" | "MASTERCMS_TPL_TABLE" | "newsPost_content"
        | "PhotoCMS_Caption" | "इनुपट-" | "इनपुट-" | "<p>-" | r#"<p class="loc">"# | "（出典："
        | "Fonte <a " | "Fonte: " | "<strong>来源：" | "本文摘自" | " News]</p>"
        | "Assessoria de imprensa" | "<strong>Fuentes:" | "data-byline-prefix"
        | "self-generated" | "Con información de " | "news-source-header" | "twitter-tweet"
        | "Źródło:" | "Imagen principal de ",
    wp_block_table: "wp-block-table",
    source: "Source",
    ck_editor: "ck-editor",
    arabic_source: "المص",
    et_pb_post_content: "et_pb_post_content",
    et_pb_text_inner: "et_pb_text_inner",
    note_as_of: "Note: As of ",
    jumplink: "jumplink",
    p_sub_title: "pSubTitle",
    display_flex: "display:flex",
    report_figures: "table-caption" | "sheet-wrapper" | "product-box__pros-cons"
        | "stock_prices" | "asset-outlook-inline" | "oil-matrix__brand-col"
        | "qsp-price-change-percent" | "data-s-ytd" | "-data-chart" | "data-caption="
        | "td-paragraph-padding-" | "data-pane=",
    field_item: "field-item",
    rich_text: "rich-text",
    article_body_class: "article-body",
    hd_body_html: "hd-body-html",
    accordion_section_content: "accordion-section-content",
    detail_text: "detail-text",
    share_price_today: "share price today",
    financial_highlights: "Financial Highlights",
    label: "<label>",
    h1_strong: "<h1><strong>",
    figure: "<figure",
    svg_text: "<text " | "<text>",
    svg: "<svg",
    plot: "plot",
    legend: "legend",
    article_summary: "article-summary",
    report_details: "postie-post" | "ckeCaption" | "story-contents__font-paragraph",
    bold_colon: ":</strong>",
    li: "<li>",
    p_strong: "<p><strong>",
    opening_blocks: "news-description-content" | "article__standfirst" | "free-layout-area"
        | "PortalsOpenerContentPage-content" | "article-body mt-6" | "content_builder"
        | "news-columns",
    story_notes: "research-rich-text" | "</li></p></section>" | ">DIARY<" | "xl65"
        | "ac-single-post--marquee--caption" | "content_highlight" | "aref-link"
        | "&#8211; <a href=" | "ag-climate-card",
    openers: "single-excerpt" | "standard-custom" | "tdb-block-inner"
        | "b-good-to-know__content" | "lf-gut-blog-post-cta-efference__lede"
        | "storyParagraphFigure" | "linha-fina" | "__cardTitle" | "teaserText"
        | "c-article-abstract" | "__LeadArtFigcaption" | "b-lead-art" | "_bajadaNoticia"
        | "ArticleRender_article__" | "tier-price" | "ql-editor",
    field_name_body: "field--name-body",
    field_type_text_with_summary: "field--type-text-with-summary",
    entry_content: "entry-content",
    blank_div: "<div> </div>",
    inner_link_tag: "inner-link-tag",
    h3: "<h3",
    body_opener: "</aside><div>" | "leading-relaxed" | ">* ",
    anchored_lines: "media-element-container" | "article-body-content"
        | "article__figure-caption" | "original-v2" | "gr_texto_articulo" | "legenda-foto"
        | "media-caption" | "pic_caption" | "InlineImage-imageEmbedCaption" | "封面图",
    founded_in: "Founded in:",
    managing_director: "Managing director:",
    photo_layout: "photo-layout" | "__fig-caption",
    google_anno_sc: "google-anno-sc",
    wp_element_caption: "wp-element-caption",
    lightbox_trigger: "lightbox-trigger",
    featured_video: "FeaturedVideo",
    featured_media: "FeaturedMedia",
    body_items_wrapper: "bodyItems-wrapper",
    price_cells: "</sup>" | "<li><div" | "<li><span" | "</div></li>" | "</span></li>",
    link_colon: "</a>:",
    cellpadding_0: "cellpadding=\"0\"",
    quote_hdr: "quote-hdr",
    paywall_label: "paywall__label",
}
