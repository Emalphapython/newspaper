//! A show-more control can continue a visible series of headed entries.
//! Inserting after selection keeps the longer panel from displacing the
//! original report or the conclusion that follows the series.
use super::{active_script, matching_article, ArticleRecord};
use crate::{heading_tag, hidden, layout_recovery::Page, normalize, owner_layout, Article};
use regex::Regex;
use scraper::{ElementRef, Html};
use std::{collections::HashSet, sync::LazyLock};

// Recognize a direct click binding without executing JavaScript. Match
// the two DOM lookups, the unconditional display change and its caller.
// A string, comment, conditional fetch or unrelated handler is insufficient.
fn opens(script: &str, panel: &str, button: &str) -> bool {
    static CLICK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?x-u)\A\s*\(function\s*\(\)\s*\{\s*",
            r#"(?:var|let|const)\s+(\w+)\s*=\s*document\.getElementById\("([-\w]+)"\);\s*"#,
            r#"(?:var|let|const)\s+(\w+)\s*=\s*document\.getElementById\("([-\w]+)"\);\s*"#,
            r"if\s*\(!(\w+)\)\s*\{\s*return;\s*\}\s*",
            r"function\s+(\w+)\(\)\s*\{\s*",
            r#"(\w+)\.style\.display\s*=\s*"block";\s*"#,
            r#"if\s*\((\w+)\)\s*\{\s*(\w+)\.style\.display\s*=\s*"none";\s*\}\s*\}\s*"#,
            r"if\s*\((\w+)\)\s*\{\s*(\w+)\.onclick\s*=\s*function\((\w+)\)\s*\{\s*",
            r"(\w+)\.preventDefault\(\);\s*(\w+)\(\);\s*\};\s*\}",
        ))
        .unwrap()
    });
    let Some(code) = script.trim().strip_suffix("})();") else {
        return false;
    };
    let Some(captures) = CLICK.captures(code) else {
        return false;
    };
    let (
        prefix,
        [p, pid, b, bid, guard, show, opened, check, closed, enabled, clicked, event, arg, call],
    ) = captures.extract();
    let tail = normalize(&code[prefix.len()..]);
    // Permit fragment scrolling that calls the same action, not arbitrary
    // subsequent mutations of the panel, control or handler.
    if !tail.is_empty() {
        if !tail.starts_with("function ") || !tail.contains("location.hash") {
            return false;
        }
        let nav = tail
            .replace(&format!("{p}.contains("), "(")
            .replace(&format!("{show}();"), "");
        if nav
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|word| {
                word == b || word == p || word == show || matches!(word, "onclick" | "display")
            })
        {
            return false;
        }
    }
    pid == panel
        && bid == button
        && p != b
        && show != p
        && show != b
        && p == guard
        && p == opened
        && b == check
        && b == closed
        && b == enabled
        && b == clicked
        && show == call
        && event == arg
        && event != show
}

fn excluded(n: ElementRef, url: &str) -> bool {
    owner_layout::disputed_report(n, url)
        || n.attr("popover").is_some()
        || n.attr("data-story-url").is_some()
        || n.attr("data-href").is_some()
        || n.attr("role") == Some("article")
        || hidden(n, true, &HashSet::new(), false, false)
}

fn loose_text(n: ElementRef) -> bool {
    n.children()
        .any(|c| c.value().as_text().is_some_and(|s| !s.trim().is_empty()))
}

fn entries<'a>(
    nodes: impl Iterator<Item = ElementRef<'a>>,
    class: &str,
    url: &str,
    selected: &HashSet<&str>,
) -> Option<Vec<String>> {
    let mut lines = Vec::new();
    let mut count = 0;
    for item in nodes {
        if item.value().name() != "div"
            || loose_text(item)
            || item.attr("class") != Some(class)
            || item.descendent_elements().any(|n| {
                excluded(n, url)
                    || n.value().attrs().any(|(name, _)| {
                        matches!(name, "itemscope" | "itemtype" | "itemprop" | "onclick")
                    })
                    || n != item
                        && n.parent() != Some(*item)
                        && !matches!(
                            n.value().name(),
                            "img" | "a" | "strong" | "b" | "em" | "i" | "span"
                        )
            })
        {
            return None;
        }
        let mut children = item.child_elements();
        let heading = children.next()?;
        if !heading_tag(heading.value().name()) || owner_layout::linked_heading(heading) {
            return None;
        }
        lines.push(normalize(&heading.text().collect::<String>()));
        let start = lines.len();
        for node in children {
            if matches!(node.value().name(), "img" | "figure")
                && node.text().all(|s| s.trim().is_empty())
            {
                continue;
            }
            // Short updates, including unspaced languages and styled
            // paragraphs, count as prose when the public record agrees.
            if node.value().name() != "p"
                || !node.descendants().any(|c| {
                    c.value().as_text().is_some_and(|s| !s.trim().is_empty())
                        && !c
                            .ancestors()
                            .take_while(|e| e.id() != node.id())
                            .filter_map(ElementRef::wrap)
                            .any(|e| e.value().name() == "a")
                })
            {
                return None;
            }
            let line = normalize(&node.text().collect::<String>());
            if selected.contains(line.as_str()) {
                return None;
            }
            lines.push(line);
        }
        if lines.len() == start {
            return None;
        }
        count += 1;
    }
    (count >= 2).then_some(lines)
}

pub(crate) fn expanded_sections(
    doc: &Html,
    url: &str,
    article: &Article,
) -> Option<(usize, String)> {
    let root = doc.root_element();
    let mut scripts = root.descendent_elements().filter(|n| {
        active_script(*n)
            && n.value().attrs().next().is_none()
            && n.text()
                .any(|s| s.len() < 8192 && s.contains(".onclick") && s.contains(".style.display"))
    });
    let script = scripts.next()?;
    let mut before = script.prev_siblings().filter_map(ElementRef::wrap);
    let control = before.next()?;
    let panel = before.next()?;
    let button = control.attr("id")?;
    let id = panel.attr("id")?;
    if scripts.next().is_some()
        || loose_text(panel)
        || control.value().name() != "a"
        || button == id
        || control
            .value()
            .attrs()
            .any(|(key, _)| !matches!(key, "id" | "class"))
        || control.child_elements().next().is_some()
        || control.text().all(|s| s.trim().is_empty())
        || panel.value().name() != "div"
        || panel
            .value()
            .attrs()
            .any(|(key, _)| !matches!(key, "id" | "style"))
        || !matches!(
            panel.attr("style")?.trim().trim_end_matches(';'),
            "display:none" | "display: none"
        )
        || crate::restricted_region(panel)
        || super::conflicting_labels(panel, url)
        || !opens(script.text().next()?, id, button)
    {
        return None;
    }
    let heading = root
        .descendent_elements()
        .find(|n| n.value().name() == "h1")?;
    let owner = heading
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|n| n.value().name() == "article")?;
    let page = Page::new(doc, url);
    // A second binding or a local style hiding this panel contradicts
    // the simple show-more contract. No script is evaluated here.
    let refs = [
        format!("'{id}'"),
        format!("\"{id}\""),
        format!("'{button}'"),
        format!("\"{button}\""),
    ];
    let local_ids: HashSet<_> = panel
        .descendent_elements()
        .filter_map(|n| n.attr("id"))
        .chain([id, button])
        .collect();
    if !panel.ancestors().any(|n| n.id() == owner.id())
        || root.descendent_elements().any(|n| {
            n != script && active_script(n) && n.text().any(|s| refs.iter().any(|r| s.contains(r)))
                || n.value().name() == "style"
                    && n.text().any(|css| {
                        css.split('}').any(|rule| {
                            rule.split_once('{')
                                .is_some_and(|(selectors, declarations)| {
                                    crate::inline_hidden_style(declarations)
                                        && selectors.split('#').skip(1).any(|s| {
                                            local_ids.contains(
                                                s.split(|c: char| {
                                                    !c.is_alphanumeric() && !matches!(c, '_' | '-')
                                                })
                                                .next()
                                                .unwrap_or(""),
                                            )
                                        })
                                })
                        })
                    })
                || n != control && n.attr("id") == Some(button)
                || n != panel && n.attr("id") == Some(id)
                || n != heading && n.value().name() == "h1"
                || n != owner && n.value().name() == "article"
        })
        || control
            .ancestors()
            .chain(control.descendants())
            .chain(heading.ancestors())
            .chain(heading.descendants())
            .filter_map(ElementRef::wrap)
            .any(|n| excluded(n, url))
        || normalize(&heading.text().collect::<String>()) != article.title
        || !page.agrees("og:title", true, |s| s == article.title)
        || !page.agrees("og:type", true, |s| s == "article")
        || !page.agrees("og:url", true, |s| super::permalink(url, Some(s)) == s)
        || !page.agrees("access", false, |s| matches!(s, "public" | "free"))
        || !page.permits_recovery()
    {
        return None;
    }
    let ArticleRecord::Single(body) =
        matching_article(doc, &article.title, url, "Article", |item, _, addressed| {
            if !addressed || item["isAccessibleForFree"] != true || item.get("hasPart").is_some() {
                return None;
            }
            if let Some(id) = item.get("@id") {
                if !super::same_article_address(url, id.as_str()?.split('#').next()?) {
                    return None;
                }
            }
            Some(normalize(item["articleBody"].as_str()?))
        })
    else {
        return None;
    };
    let class = panel.child_elements().next()?.attr("class")?.trim();
    let parent = panel.parent().and_then(ElementRef::wrap)?;
    let visible = entries(
        parent.child_elements().take_while(|e| *e != panel),
        class,
        url,
        &HashSet::new(),
    )?;
    let selected = article.text.split("\n\n").collect();
    let more = entries(panel.child_elements(), class, url, &selected)?;
    // The complete series must occur contiguously in the publisher's report.
    // Consecutive text nodes can be serialized with or without a space.
    let mut seen = HashSet::new();
    if !visible
        .iter()
        .chain(&more)
        .all(|s| !s.is_empty() && seen.insert(s))
    {
        return None;
    }
    // A series heading can also occur in the introduction. Locate the
    // whole series, not just its first word.
    let first = visible.first()?;
    let mut matches = body.match_indices(first).filter_map(|(start, _)| {
        if start != 0 && !body[..start].ends_with(' ') {
            return None;
        }
        visible
            .iter()
            .chain(&more)
            .try_fold(&body[start..], |rest, line| {
                rest.trim_start().strip_prefix(line)
            })
    });
    let rest = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let opening = visible.join("\n\n");
    let (prefix, suffix) = article.text.split_once(&opening)?;
    if !rest.is_empty() && !rest.starts_with(' ')
        || !prefix.is_empty() && !prefix.ends_with("\n\n")
        || !suffix.is_empty() && !suffix.starts_with("\n\n")
        || suffix.contains(&opening)
    {
        return None;
    }
    Some((
        prefix.len() + opening.len(),
        format!("\n\n{}", more.join("\n\n")),
    ))
}
