//! Restore a visible detail only at a selected paragraph boundary.
use super::{excluded_caption, named, next_element, normalize, unrelated_detail};
use scraper::{ElementRef, Html, Selector};
use std::sync::LazyLock;

fn text(e: ElementRef) -> String {
    normalize(&e.text().collect::<String>())
}

fn excluded(block: ElementRef) -> bool {
    block
        .ancestors()
        .chain(block.descendants())
        .filter_map(ElementRef::wrap)
        .any(unrelated_detail)
}

// An opening photograph can live in the story header, one layout away
// from the first paragraph. Verify the publisher's chosen image, headline
// and selected opening before joining the public caption to that lead.
pub(super) fn header_report<'a>(
    doc: &Html,
    url: &str,
    title: &str,
    body: &str,
    figure: ElementRef,
    caption: &'a str,
) -> Option<&'a str> {
    use super::{embedded, heading_tag, owner_layout};
    let header = ElementRef::wrap(figure.parent()?)?;
    if header.value().name() != "header" || figure.value().name() != "figure" || url.is_empty() {
        return None;
    }
    let prose = caption.split('©').next()?.trim_end();
    if !prose.ends_with(['.', '!', '?', '。', '！', '？', '।', '؟'])
        || prose.chars().nth(39).is_none()
        || normalize(body).contains(prose)
    {
        return None;
    }
    let conflict = |e: ElementRef| {
        (if matches!(e.value().name(), "figure" | "figcaption" | "img") {
            owner_layout::uncertain_source(e, url)
        } else {
            owner_layout::article_conflict(e, url)
        }) || owner_layout::comment_markup(e)
            || named(e, "promotion")
            || named(e, "promotional")
            || super::has_itemprop(e, "creditText")
            || ["data-story-url", "data-article-url"]
                .into_iter()
                .any(|k| e.attr(k).is_some_and(|s| s != url))
    };
    if figure
        .ancestors()
        .filter_map(ElementRef::wrap)
        .chain(figure.descendent_elements())
        .chain(std::iter::once(figure))
        .any(conflict)
    {
        return None;
    }
    let mut elements = figure.child_elements();
    let image = elements.next()?;
    if image.value().name() != "img"
        || elements.next()?.value().name() != "figcaption"
        || elements.next().is_some()
    {
        return None;
    }
    let src = image.attr("src")?.trim();
    if src.is_empty() {
        return None;
    }
    let mut covers = doc
        .root_element()
        .descendent_elements()
        .filter(|e| e.value().name() == "meta" && e.attr("property") == Some("og:image"));
    let cover = covers.next()?;
    if cover.attr("content")?.trim() != src
        || ElementRef::wrap(cover.parent()?)?.value().name() != "head"
        || covers.next().is_some()
    {
        return None;
    }
    let story = header
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "article")?;
    // A heading, a cover and the first selected paragraph must be the
    // first three editorial elements. Intervening sections break ownership.
    let mut anchors = story.descendent_elements().filter(|e| {
        let tag = e.value().name();
        *e != story
            && (matches!(tag, "h1" | "article" | "figure")
                || heading_tag(tag)
                || (tag == "p" && !text(*e).is_empty()))
    });
    let heading = anchors.next()?;
    if heading.value().name() != "h1"
        || heading.parent()?.id() != header.id()
        || conflict(heading)
        || owner_layout::linked_heading(heading)
        || anchors.next()? != figure
    {
        return None;
    }
    let lead = anchors.next()?;
    let line = body.lines().next()?;
    if lead.value().name() != "p"
        || line.chars().nth(44).is_none()
        || text(lead) != line
        || excluded(lead)
        || lead.ancestors().filter_map(ElementRef::wrap).any(conflict)
    {
        return None;
    }
    let name = text(heading);
    match embedded::matching_cover(doc, &name, url, src, caption) {
        embedded::ArticleRecord::Conflict => None,
        embedded::ArticleRecord::Missing if name != normalize(title) => None,
        _ => Some(prose),
    }
}

// A cover photo or a lead split off by a floating ad can precede the
// selected text. Bind it to the first paragraph of the same article.
fn restore_opening(line: ElementRef, body: &mut String) {
    static HEAD: LazyLock<Selector> =
        LazyLock::new(|| Selector::parse(":scope > div.content > p").unwrap());
    let Some(parent) = line.parent().and_then(ElementRef::wrap) else {
        return;
    };
    let anchor = match line.value().name() {
        "figcaption" => {
            if excluded_caption(line)
                || !parent.child_elements().any(|n| {
                    n.value().name() == "img" && n.attr("alt") == Some(text(line).as_str())
                })
            {
                return;
            }
            parent
                .parent()
                .and_then(ElementRef::wrap)
                .and_then(next_element)
        }
        "p" => {
            // Only the first paragraph belongs to the lead. Its sibling
            // role=link is an injected offer and must stay out of the text.
            if !next_element(line)
                .is_some_and(|ad| named(ad, "google-anno-sc") && ad.attr("role") == Some("link"))
                || !line
                    .child_elements()
                    .all(|e| e.value().name() == "span" && named(e, "google-anno-t"))
                || line
                    .descendent_elements()
                    .any(|e| e != line && e.value().name() != "span")
            {
                return;
            }
            parent
                .parent()
                .and_then(ElementRef::wrap)
                .and_then(next_element)
                .filter(|e| {
                    e.value().name() == "a"
                        && text(*e).is_empty()
                        && e.child_elements().any(|i| i.value().name() == "img")
                })
                .and_then(next_element)
                .and_then(|e| e.child_elements().next())
        }
        _ => {
            if !parent.child_elements().any(|f| {
                f.value().name() == "figure"
                    && f.child_elements().any(|e| e.value().name() == "img")
            }) || excluded(parent)
            {
                return;
            }
            parent
                .parent()
                .and_then(ElementRef::wrap)
                .and_then(|header| header.parent())
                .and_then(ElementRef::wrap)
                .and_then(|article| article.select(&HEAD).next())
        }
    };
    let Some(p) = anchor.filter(|e| e.value().name() == "p" && !unrelated_detail(*e)) else {
        return;
    };
    let opening = text(p);
    if opening.chars().count() < 30 || body.lines().next() != Some(&opening) || excluded(line) {
        return;
    }
    let value = text(line);
    if (25..=600).contains(&value.chars().count()) && !body.contains(&value) {
        body.insert_str(0, &format!("{value}\n\n"));
    }
}

fn restore_profile(row: ElementRef, body: &mut String) {
    let Some(other) = next_element(row) else {
        return;
    };
    let Some(p) = next_element(other).and_then(|d| d.child_elements().next()) else {
        return;
    };
    if p.value().name() != "p"
        || unrelated_detail(p)
        || body.lines().next() != Some(text(p).as_str())
    {
        return;
    }
    for (n, label) in [(row, "Founded in:"), (other, "Managing director:")] {
        if excluded(n)
            || n.child_elements().count() != 1
            || !n.child_elements().any(|s| {
                s.value().name() == "span"
                    && s.child_elements().next().is_none()
                    && !text(s).is_empty()
                    && text(n) == format!("{label} {}", text(s))
            })
            || text(n).chars().count() > 100
            || body.contains(&text(n))
        {
            return;
        }
    }
    body.insert_str(0, &format!("{}\n\n{}\n\n", text(row), text(other)));
}

fn restore_cover_details(doc: &Html, body: &mut String) {
    static COVERS: LazyLock<Selector> = LazyLock::new(|| {
        Selector::parse(
            ".foto-com-creditos, div:first-child > span:only-child, article > header > .article__figure-wrapper > .article__figure-caption:only-of-type, article > div:first-child > figure.photo-layout:only-child > figcaption, .article-body > div:first-child > div:only-child > p:first-child, .InlineImage-imageEmbed, .article-content > p > span:only-child",
        )
        .unwrap()
    });
    for block in doc.select(&COVERS) {
        if matches!(block.value().name(), "figcaption" | "p")
            || named(block, "article__figure-caption")
        {
            if block.value().name() == "p" || block.child_elements().next().is_none() {
                restore_opening(block, body);
            }
            continue;
        }
        if block.value().name() == "span"
            && block
                .parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| p.value().name() == "div")
        {
            if let Some(row) = block
                .parent()
                .and_then(ElementRef::wrap)
                .filter(|p| p.text().next().is_some_and(|s| s.trim() == "Founded in:"))
            {
                restore_profile(row, body);
            }
            continue;
        }
        if block.value().name() == "span" {
            // A cover disclosure may follow the editorial credits. Skip only
            // short, labeled credits back to the last selected paragraph.
            let note = text(block);
            if !note.starts_with("注：")
                || !note.contains("封面图")
                || !note.ends_with("生成")
                || note.chars().count() > 48
                || body.contains(&note)
                || block.child_elements().next().is_some()
            {
                continue;
            }
            let Some(p) = block.parent().and_then(ElementRef::wrap) else {
                continue;
            };
            if text(p) != note || excluded(p) {
                continue;
            }
            for prev in p.prev_siblings().filter_map(ElementRef::wrap).take(6) {
                if prev.value().name() != "p" || excluded(prev) {
                    break;
                }
                let line = text(prev);
                if line.chars().count() >= 20 && body.lines().next_back() == Some(&line) {
                    body.push_str("\n\n");
                    body.push_str(&note);
                    break;
                }
                if line.chars().count() > 24
                    || !["编辑：", "校对：", "制作：", "审核："]
                        .iter()
                        .any(|k| line.starts_with(k))
                {
                    break;
                }
            }
            continue;
        }
        let Some(group) = next_element(block) else {
            continue;
        };
        let Some(first) = group.child_elements().next() else {
            continue;
        };
        if first.value().name() != "p" || excluded(first) || excluded(block) {
            continue;
        }
        let lead = text(first);
        if lead.chars().count() < 30 || body.lines().next() != Some(&lead) {
            continue;
        }
        let (caption, placeholder) = if named(block, "foto-com-creditos") {
            ("legenda-foto", false)
        } else {
            ("InlineImage-imageEmbedCaption", true)
        };
        if !block.descendent_elements().any(|n| {
            n.value().name() == "img" || (placeholder && named(n, "InlineImage-imagePlaceholder"))
        }) {
            continue;
        }
        let Some(label) = block.descendent_elements().find(|n| named(*n, caption)) else {
            continue;
        };
        let value = text(label);
        if label.child_elements().next().is_none()
            && (30..=600).contains(&value.chars().count())
            && !body.contains(&value)
        {
            body.insert_str(0, &format!("{value}\n\n"));
        }
    }
}

// Some wire articles put the still-photo description in the featured
// video wrapper. Require the photo credit and the selected opening paragraph.
fn restore_featured_photo(doc: &Html, body: &mut String) {
    static LABELS: LazyLock<Selector> =
        LazyLock::new(|| Selector::parse(".FeaturedMedia aside.FeaturedVideo span").unwrap());
    for label in doc.select(&LABELS).take(32) {
        if label.child_elements().next().is_some() {
            continue;
        }
        let caption = text(label);
        if !caption.ends_with("via AP)")
            || !(60..=500).contains(&caption.chars().count())
            || body.contains(&caption)
        {
            continue;
        }
        let Some(video) = label
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|n| named(*n, "FeaturedVideo"))
        else {
            continue;
        };
        if super::excluded_photo(video)
            || label
                .ancestors()
                .filter_map(ElementRef::wrap)
                .chain([label])
                .any(|e| e != video && unrelated_detail(e))
            || !video
                .descendent_elements()
                .any(|e| e.value().name() == "img" && !unrelated_detail(e))
        {
            continue;
        }
        let Some(article) = video
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|n| n.attr("id") == Some("FITTArticle"))
        else {
            continue;
        };
        if article
            .descendent_elements()
            .skip_while(|n| *n != video)
            .find(|n| n.value().name() == "p")
            .is_some_and(|p| !excluded(p) && body.lines().next() == Some(text(p).as_str()))
        {
            body.insert_str(0, &format!("{caption}\n\n"));
            break;
        }
    }
}

// Composite layouts group several paragraphs in one sibling. Match the
// selected lines at both edges, never the full text of an intervening ad.
fn restore_photo_rows(doc: &Html, body: &mut String) {
    static ROWS: LazyLock<Selector> = LazyLock::new(|| {
        Selector::parse(
        "td.media-caption, .elem_content_divide_block, .elem_pic, figure.wp-block-image, .entry-content figure"
    ).unwrap()
    });
    for row in doc.select(&ROWS).take(96) {
        let row = if named(row, "media-caption") {
            let Some(table) = row
                .ancestors()
                .filter_map(ElementRef::wrap)
                .find(|n| n.value().name() == "table")
            else {
                continue;
            };
            table
        } else {
            row
        };
        let Some(next) = next_element(row) else {
            continue;
        };
        let Some(prev) = row
            .prev_siblings()
            .filter_map(ElementRef::wrap)
            .find(|e| e.value().name() != "aside")
        else {
            continue;
        };
        if unrelated_detail(prev)
            || unrelated_detail(next)
            || row
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(unrelated_detail)
            || unrelated_detail(row)
        {
            continue;
        }
        let value = if row.value().name() == "figure" {
            let Some(label) = row
                .child_elements()
                .find(|e| e.value().name() == "figcaption")
            else {
                continue;
            };
            let Some(image) = row.child_elements().find(|e| e.value().name() == "img") else {
                continue;
            };
            if excluded_caption(label) || excluded(label) || unrelated_detail(image) {
                continue;
            }
            if named(label, "wp-element-caption")
                && row.child_elements().any(|e| named(e, "lightbox-trigger"))
            {
                // Keep only the visible description repeated verbatim in alt,
                // dropping the external source link after the description.
                let Some(alt) = image.attr("alt") else {
                    continue;
                };
                if alt.chars().count() < 50 || !text(label).starts_with(alt) {
                    continue;
                }
                alt.to_owned()
            } else if row.child_elements().any(|e| e.value().name() == "noscript")
                && next.child_elements().any(|e| e.value().name() == "h2")
                && label.child_elements().next().is_none()
            {
                text(label)
            } else {
                continue;
            }
        } else {
            if excluded(row) || !row.descendent_elements().any(|e| e.value().name() == "img") {
                continue;
            }
            let captions: Vec<_> = row
                .descendent_elements()
                .filter(|e| {
                    (named(*e, "media-caption") || named(*e, "pic_caption"))
                        && e.child_elements().next().is_none()
                })
                .map(text)
                .collect();
            captions.join("\n\n")
        };
        if !(8..=600).contains(&value.chars().count())
            || value.split("\n\n").any(|v| body.contains(v))
        {
            continue;
        }
        let left = normalize(&prev.text().collect::<Vec<_>>().join(" "));
        let compact = text(prev);
        let right = text(next);
        let mut matches = body.match_indices("\n\n").filter(|(i, _)| {
            let before = body[..*i].rsplit("\n\n").next().unwrap_or_default();
            let after = body[*i + 2..].split("\n\n").next().unwrap_or_default();
            before.chars().count() >= 10
                && after.chars().count() >= 10
                && (left.ends_with(before) || compact.ends_with(before))
                && (right.starts_with(after)
                    || next
                        .child_elements()
                        .any(|n| n.value().name() == "h2" && text(n) == after))
        });
        if let Some((i, _)) = matches.next() {
            if matches.next().is_none() {
                body.insert_str(i, &format!("\n\n{value}"));
            }
        }
    }
}

pub(super) fn restore(doc: &Html, body: &mut String) {
    restore_photo_rows(doc, body);
    restore_featured_photo(doc, body);
    restore_cover_details(doc, body);
    static BLOCKS: LazyLock<Selector> = LazyLock::new(|| {
        Selector::parse(
        ".media-element-container > .img-caption, .original-v2 > .np-text, .original-v2 > .np-image, .original-v2 > blockquote.np-quote-small, .gr_contenido_de_articulo > .gr_texto_articulo, figure > figcaption, .article-body-content > div"
    ).unwrap()
    });
    for line in doc.select(&BLOCKS).take(64) {
        let schedule = line.value().name() == "div"
            && line
                .parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|p| named(p, "article-body-content"));
        if schedule
            && (line.value().attrs().next().is_some()
                || line.child_elements().next().is_some()
                || !line.text().any(|s| {
                    s.split_once(": ").is_some_and(|(label, detail)| {
                        label
                            .split_whitespace()
                            .any(|w| w.parse::<u8>().is_ok_and(|day| (1..=31).contains(&day)))
                            || detail
                                .as_bytes()
                                .windows(4)
                                .any(|w| matches!(w, [b'0'..=b'9', b':', b'0'..=b'5', b'0'..=b'9']))
                    })
                }))
        {
            continue;
        }
        let figure = line.value().name() == "figcaption";
        let source = named(line, "img-caption");
        let block = if figure || source {
            let Some(parent) = line.parent().and_then(ElementRef::wrap) else {
                continue;
            };
            parent
        } else {
            line
        };
        let line = if named(line, "np-image") {
            if !line
                .descendent_elements()
                .any(|n| n.value().name() == "img")
            {
                continue;
            }
            let Some(label) = line.descendent_elements().find(|n| named(*n, "np-caption")) else {
                continue;
            };
            label
        } else {
            line
        };
        // Only inline styling can be flattened without losing text boundaries.
        if line.descendent_elements().filter(|n| *n != line).any(|n| {
            !matches!(
                n.value().name(),
                "span" | "b" | "i" | "em" | "strong" | "small"
            )
        }) {
            continue;
        }
        let value = text(line);
        if !(8..=600).contains(&value.chars().count()) || body.contains(&value) || excluded(block) {
            continue;
        }
        // excluded(block) already checked every image, caption and wrapper.
        if figure
            && !block.descendent_elements().any(|n| {
                n.value().name() == "img"
                    && (n.attr("alt") == Some(value.as_str())
                        || (n.attr("alt") == Some("")
                            && line
                                .attr("class")
                                .is_some_and(|c| c.ends_with("__fig-caption"))
                            && line.child_elements().count() == 1
                            && value.chars().count() >= 20))
            })
        {
            continue;
        }
        if source
            && (!value.starts_with("Source: ")
                || !block
                    .descendent_elements()
                    .any(|n| n.value().name() == "img"))
        {
            continue;
        }
        let Some(prev) = block
            .prev_siblings()
            .filter_map(ElementRef::wrap)
            .take(2)
            .find(|e| {
                !(schedule
                    && e.value().name() == "div"
                    && text(*e).is_empty()
                    && e.child_elements().any(|c| c.value().name() == "br"))
            })
        else {
            continue;
        };
        let left = text(prev);
        if left.is_empty() || unrelated_detail(prev) {
            continue;
        }
        // Photo-only selections and a closing quotation have no second anchor.
        if (named(line, "gr_texto_articulo")
            && named(prev, "videoholder")
            && line.child_elements().next().is_none()
            && prev
                .descendent_elements()
                .any(|n| named(n, "gr_pie_de_foto") && text(n) == *body)
            && body == &left)
            || (named(line, "np-quote-small")
                && named(prev, "np-text")
                && value.starts_with('「')
                && value.ends_with('」')
                && body.lines().next_back() == Some(&left))
        {
            body.push_str("\n\n");
            body.push_str(&value);
            continue;
        }
        let Some(next) = next_element(block) else {
            continue;
        };
        let right = text(next);
        if schedule && !left.contains(':') && !right.contains(':') {
            continue;
        }
        if left.chars().count() < 10 || right.chars().count() < 10 || unrelated_detail(next) {
            continue;
        }
        let pair = format!("{left}\n\n{right}");
        if let Some((i, _)) = body.match_indices(&pair).next() {
            if (i == 0 || body[..i].ends_with("\n\n"))
                && (i + pair.len() == body.len() || body[i + pair.len()..].starts_with("\n\n"))
                && !body[i + pair.len()..].contains(&pair)
            {
                body.insert_str(i + left.len(), &format!("\n\n{value}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_requires_the_entire_figure_to_be_public() {
        let selected =
            "The survey reached 500 households.\n\nThe previous round reached 400 households.";
        let caption = "Regional sample sizes";
        for (attrs, extra, public) in [
            ("", "", true),
            ("class='locked'", "", false),
            ("", "<span data-ad-slot='1'></span>", false),
            ("", "<img hidden>", false),
        ] {
            let doc = Html::parse_document(&format!(
                "<p>The survey reached 500 households.</p><figure {attrs}><img alt='{caption}'>{extra}<figcaption>{caption}</figcaption></figure><p>The previous round reached 400 households.</p>"
            ));
            let mut body = selected.to_owned();
            restore(&doc, &mut body);
            assert_eq!(body.contains(caption), public, "{attrs} {extra}");
        }
    }
}
