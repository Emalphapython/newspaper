//! A server-approved, initially hidden article. Require a literal affirmative
//! response, matching identity and lead. Never evaluate JS or inspect its data.
use super::{
    embedded::{active_script, conflicting_url},
    embedded_restricted, hidden, normalize, recovery_locked,
};
use regex::Regex;
use scraper::{ElementRef, Html};
use std::sync::LazyLock;

fn success(script: &str, key: &str) -> bool {
    static SUCCESS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r##"(?x)\A\s*var\s+key\s*=\s*"([0-9]+)";\s*
    \$\(document\)\.ready\(function\s*\(\)\s*\{\s*
    if\("S"\s*==\s*"S"\)\s*\{\s*(?://[^\r\n]*\r?\n\s*)?
    const\s+articleEnc\s*=\s*decodeURIComponent\("(?:[A-Za-z0-9+/=_-]|%2[BbFf]|%3[Dd])+"\);\s*
    ArticleAjaxListener\.init\(articleEnc\);\s*
    \}\s*else\s*\{\s*alert\("[^"\r\n]*"\);\s*
    \$\("\#articleContents"\)\.html\(""\);\s*(?://[^\r\n]*\r?\n\s*)?
    location\.href="/";\s*\}\s*\}\);\s*\z"##,
        )
        .unwrap()
    });
    script.len() < 128 * 1024 && SUCCESS.captures(script).is_some_and(|c| &c[1] == key)
}

pub(super) fn recover(doc: &Html, html: &str, url: &str) -> Option<(String, String)> {
    let root = doc.root_element();
    let parsed = url::Url::parse(url).ok()?;
    let key = parsed.path_segments()?.next_back()?;
    if parsed.scheme() != "https"
        || conflicting_url(root, url)
        || recovery_locked(doc, html)
        || embedded_restricted(doc, html)
    {
        return None;
    }
    let meta = |name: &str| {
        let mut matches = root
            .descendent_elements()
            .filter(|e| e.value().name() == "meta" && e.attr("property") == Some(name));
        let v = matches.next()?.attr("content")?.trim();
        (matches.next().is_none() && !v.is_empty()).then_some(v)
    };
    if meta("og:type")? != "article" || meta("og:url")? != url {
        return None;
    }
    let mut scripts = root.descendent_elements().filter(|e| {
        active_script(*e)
            && e.text()
                .any(|s| s.contains("articleContents") || s.contains("ArticleAjaxListener.init"))
    });
    let script = scripts.next()?;
    if scripts.next().is_some()
        || script.value().attrs().next().is_some()
        || script
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|e| hidden(e, true, &Default::default(), false, false))
        || !success(script.text().next()?, key)
    {
        return None;
    }
    let mut bodies = root
        .descendent_elements()
        .filter(|e| e.attr("id") == Some("articleContents"));
    let body = bodies.next()?;
    if bodies.next().is_some()
        || body.value().name() != "div"
        || body.attr("style")? != "display: none;"
        || body
            .value()
            .attrs()
            .any(|(k, _)| !matches!(k, "id" | "class" | "style"))
        || body.attr("class").is_some_and(|v| v != "__contents")
    {
        return None;
    }
    let mut main = false;
    for ancestor in body.ancestors().filter_map(ElementRef::wrap) {
        if hidden(ancestor, true, &Default::default(), false, false) {
            return None;
        }
        main |= ancestor.value().name() == "main";
    }
    if !main {
        return None;
    }
    let mut paragraphs = Vec::new();
    for child in body.child_elements() {
        match child.value().name() {
            "figure" => continue,
            "p" if child.value().attrs().next().is_none()
                && child.child_elements().all(|e| {
                    e.value().name() == "strong"
                        && e.value().attrs().next().is_none()
                        && e.child_elements().next().is_none()
                }) =>
            {
                let p = normalize(&child.text().collect::<String>());
                if !p.is_empty() {
                    paragraphs.push(p)
                }
            }
            _ => return None,
        }
    }
    let text = paragraphs.join("\n\n");
    let intro = normalize(meta("og:description")?);
    let lead: String = intro.chars().take(60).collect();
    if paragraphs.len() < 3
        || lead.chars().count() < 40
        || !normalize(&text).trim_start_matches('"').starts_with(&lead)
    {
        return None;
    }
    Some((normalize(meta("og:title")?), text))
}
