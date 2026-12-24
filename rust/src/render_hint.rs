use super::{
    embedded_restricted, has_itemprop, hidden_control, recovery_locked, Article, ElementRef, Html,
    LazyLock, Regex,
};

/// Extraction evidence, not a probability or permission to access the page.
#[derive(Debug, PartialEq, Eq)]
pub struct RenderDecision {
    /// `content`, `blocked`, `no_evidence` or `render_required`.
    pub status: &'static str,
    pub reasons: Vec<&'static str>,
}

/// A conservative hint for callers with a browser. Never fetches the URL.
/// A negative result does not prove the page is empty.
pub fn should_render(html: &str, article: &Article) -> bool {
    diagnose(html, article).status == "render_required"
}

fn eligible_slot(e: ElementRef) -> bool {
    let body = e.value().classes().any(|c| {
        matches!(
            c,
            "news-view-content"
                | "article-body"
                | "article-content"
                | "story-body"
                | "post-content"
        )
    }) || has_itemprop(e, "articleBody");
    body && !std::iter::once(e)
        .chain(e.ancestors().filter_map(ElementRef::wrap))
        .any(|a| {
            hidden_control(a)
                || a.value()
                    .classes()
                    .any(|c| matches!(c, "hidden" | "d-none"))
                || matches!(
                    a.value().name(),
                    "template" | "noscript" | "aside" | "nav" | "footer"
                )
        })
}

fn executable(e: ElementRef) -> bool {
    matches!(
        e.attr("type")
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "" | "module" | "text/javascript" | "application/javascript"
    )
}

/// Inspect a parsed result and its original HTML. Prefer even short extracted
/// stories over speculative rendering. Only an empty story slot corroborated
/// by a loading indicator or unloaded story state and an external script
/// warrants trying a browser. Call at most once per input.
pub fn diagnose(html: &str, article: &Article) -> RenderDecision {
    static MODEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)(?:^|[,{])\s*["']?(?:post|article|story)["']?\s*:\s*(?:\{\s*\}|null\b)"#)
            .unwrap()
    });
    static ERROR: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)(?:\berror["']?\s*:\s*\{|access denied|just a moment\.\.\.|verify you are human|enable javascript and cookies to continue|page not found)"#).unwrap()
    });
    if !article.text.trim().is_empty() {
        return RenderDecision {
            status: "content",
            reasons: vec!["extracted_text"],
        };
    }
    if ERROR.is_match(html) {
        return RenderDecision {
            status: "blocked",
            reasons: vec!["error_or_challenge"],
        };
    }
    let doc = Html::parse_document(html);
    if recovery_locked(&doc, html) || embedded_restricted(&doc, html) {
        return RenderDecision {
            status: "blocked",
            reasons: vec!["restricted_access"],
        };
    }
    let (mut asset, mut model, mut slot, mut loading) = (false, false, false, false);
    for e in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
    {
        if e.value().name() == "script" {
            if e.ancestors()
                .filter_map(ElementRef::wrap)
                .any(|a| matches!(a.value().name(), "template" | "noscript"))
            {
                continue;
            }
            if let Some(src) = e.attr("src") {
                let src = src.trim();
                asset |= executable(e)
                    && !src.is_empty()
                    && !src.starts_with('#')
                    && (!src.contains(':')
                        || src.starts_with("https://")
                        || src.starts_with("http://"));
            } else if executable(e) || e.attr("type") == Some("application/json") {
                model |= e.text().any(|s| MODEL.is_match(s));
            }
        } else if eligible_slot(e) && e.text().all(|s| s.trim().is_empty()) {
            slot = true;
            loading |= e.attr("aria-busy") == Some("true")
                || e.child_elements().any(|child| {
                    !hidden_control(child)
                        && child
                            .value()
                            .classes()
                            .any(|c| matches!(c, "article-skeleton" | "story-skeleton"))
                });
        }
    }
    let mut reasons = vec!["empty_extraction"];
    if slot {
        reasons.push("empty_article_container");
    }
    if loading {
        reasons.push("loading_placeholder");
    }
    if model {
        reasons.push("unloaded_application_state");
    }
    if asset {
        reasons.push("external_script");
    }
    RenderDecision {
        status: if slot && asset && (model || loading) {
            "render_required"
        } else {
            "no_evidence"
        },
        reasons,
    }
}
