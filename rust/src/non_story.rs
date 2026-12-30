//! A reading control or a publication credit can be the entire selected body.
//! The caller retries empty results. Never remove lines from a real article here.

use super::{date, LazyLock, Regex};

fn reading_control(line: &str) -> bool {
    static CONTROL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\A(?:",
            r"(?:tap|click|press)(?: here)? to (?:enable|activate|switch to|turn on) ",
            r"(?:(?:the )?(?:reader|reading|focus) mode|",
            r"(?:a |the )?(?:layout|view) (?:that focuses on|focused on) (?:the |this )?(?:article|story))",
            r"|(?:toca|pulsa) para activar el modo de lectura",
            r"|clique para ativar o modo de leitura",
            r"|cliquez pour activer le mode de lecture",
            r")[.!]?\z",
        ))
        .unwrap()
    });
    CONTROL.is_match(line)
}

pub(super) fn attribution_or_control(text: &str) -> bool {
    text.len() <= 256 && (reading_control(text) || stamped_byline(text))
}

fn stamped_byline(text: &str) -> bool {
    if !text.contains(':') {
        return false;
    }
    // A prefix such as "By" or "Por" alone is ambiguous. Require a personal
    // name, a complete date and a clock with no trailing reporting.
    static CREDIT: LazyLock<Regex> = LazyLock::new(|| {
        let name = r"\p{Lu}[\p{L}\p{M}’'-]+";
        let stamp = r"(?:[0-9]{4}-[0-9]{1,2}-[0-9]{1,2}|[0-9]{1,2}/[0-9]{1,2}/[0-9]{4}),? [0-9]{1,2}:[0-9]{2}";
        Regex::new(&format!(
            r"\A(?i:by|por|par|redacción:|redação:) {name}(?: (?:(?:de|da|do|del|la) )*{name}){{1,2}}(?: \| |,? |\n\n)(?:({stamp})(?: (?i:([ap])\.? ?m\.?))?|([0-9]{{1,2}}) ([a-zA-Z]{{3}}) ([0-9]{{4}}) \| ([0-9]{{1,2}}:[0-9]{{2}})(?: [Hh])?)\z"
        ))
        .unwrap()
    });
    let Some(parts) = CREDIT.captures(text) else {
        return false;
    };
    if let Some(month) = parts.get(4) {
        let month = month.as_str().to_ascii_lowercase();
        let english = match month.as_str() {
            "ene" => "jan",
            "fev" => "feb",
            "abr" => "apr",
            "mai" => "may",
            "ago" => "aug",
            "set" => "sep",
            "out" => "oct",
            "dic" | "dez" => "dec",
            other => other,
        };
        let stamp = format!("{} {english} {} {}", &parts[3], &parts[5], &parts[6]);
        return chrono::NaiveDateTime::parse_from_str(&stamp, "%d %b %Y %H:%M").is_ok();
    }
    let mut stamp = parts[1].to_owned();
    if let Some(period) = parts.get(2) {
        stamp.push_str(period.as_str());
        stamp.push('m');
    }
    date::resolve("", &[stamp]).is_some()
}

// A translated wire can expose just its publication stamp and attribution.
// Require two complete lines. A fact before, after or within them survives.
pub(super) fn translated_credit(text: &str) -> bool {
    if !text.contains(':') || !text.contains("\n\n") {
        return false;
    }
    static CREDIT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\A(?:published on|veröffentlicht am|publié le|publicado el) ",
            r"([0-9]{4}-[0-9]{2}-[0-9]{2}|[0-9]{2}[./][0-9]{2}[./][0-9]{4}) ",
            r"(?:at|um|à|a las) ([0-9]{1,2}:[0-9]{2})\n\n",
            r"(?-i:\p{Lu}[\p{L}\p{M}’'-]+(?: \p{Lu}[\p{L}\p{M}’'-]+){0,2}) [-–—] ",
            r"(?:translated by|übersetzt von|traduit par|traducido por) ",
            r"(?-i:\p{Lu}[\p{L}\p{M}’'-]+(?: \p{Lu}[\p{L}\p{M}’'-]+){0,2})\z"
        ))
        .unwrap()
    });
    let Some(parts) = CREDIT.captures(text) else {
        return false;
    };
    let stamp = format!("{} {}", &parts[1], &parts[2]);
    ["%Y-%m-%d %H:%M", "%d.%m.%Y %H:%M", "%d/%m/%Y %H:%M"]
        .iter()
        .any(|fmt| chrono::NaiveDateTime::parse_from_str(&stamp, fmt).is_ok())
}

pub(crate) fn standalone(text: &str) -> bool {
    if text.is_empty() || text.len() > 256 {
        return false;
    }
    // Consume only complete notices. A date in the next paragraph belongs
    // to a byline only if the pair matches the whole credit grammar.
    let mut lines = text.split("\n\n");
    while let Some(line) = lines.next() {
        if attribution_or_control(line) || super::notice_only(line) {
            continue;
        }
        if !lines
            .next()
            .is_some_and(|next| next.contains(':') && stamped_byline(&format!("{line}\n\n{next}")))
        {
            return false;
        }
    }
    true
}
