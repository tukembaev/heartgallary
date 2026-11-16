use uuid::Uuid;

pub const NAMESPACE: &str = "6f1d8c2e-9a4b-4e1a-8c77-0b5a1e2d3f40";
pub const CATALOG_VERSION: i32 = 1;

pub fn uuid_v5(name: &str) -> Uuid {
    let ns = Uuid::parse_str(NAMESPACE).expect("namespace uuid");
    Uuid::new_v5(&ns, name.as_bytes())
}

pub fn uuid_str(name: &str) -> String {
    uuid_v5(name).to_string()
}

/// Lowercase, ё→е, trim, collapse internal whitespace.
pub fn normalize_alias(s: &str) -> String {
    let mut out = String::new();
    let mut prev_space = false;
    for ch in s.trim().chars().flat_map(|c| c.to_lowercase()) {
        let ch = if ch == 'ё' { 'е' } else { ch };
        if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out
}

/// Accent-folded lowercase for matching. Punctuation is kept.
pub fn fold(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        let lower: String = ch.to_lowercase().collect();
        for ch in lower.chars() {
            match ch {
                'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'ā' => out.push('a'),
                'ç' | 'ć' | 'č' => out.push('c'),
                'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ě' => out.push('e'),
                'ì' | 'í' | 'î' | 'ï' | 'ī' => out.push('i'),
                'ñ' | 'ń' => out.push('n'),
                'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' => out.push('o'),
                'ù' | 'ú' | 'û' | 'ü' | 'ū' => out.push('u'),
                'ý' | 'ÿ' => out.push('y'),
                'ß' => out.push_str("ss"),
                'æ' => out.push_str("ae"),
                'œ' => out.push_str("oe"),
                'ł' | 'ľ' => out.push('l'),
                'đ' => out.push('d'),
                'š' | 'ś' => out.push('s'),
                'ž' | 'ź' | 'ż' => out.push('z'),
                'ř' => out.push('r'),
                'ğ' => out.push('g'),
                'ş' => out.push('s'),
                other => out.push(other),
            }
        }
    }
    out
}

pub fn clean_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn find_years(s: &str) -> Vec<i32> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 4 <= b.len() {
        let window = &b[i..i + 4];
        let digits = window.iter().all(|c| c.is_ascii_digit());
        let before_ok = i == 0 || !b[i - 1].is_ascii_digit();
        let after_ok = i + 4 == b.len() || !b[i + 4].is_ascii_digit();
        if digits && before_ok && after_ok {
            if let Ok(y) = s[i..i + 4].parse::<i32>() {
                if (1250..=1955).contains(&y) {
                    out.push(y);
                }
            }
            i += 4;
            continue;
        }
        i += 1;
    }
    out
}

pub fn is_circa(s: &str) -> bool {
    let f = fold(s);
    f.contains("circa")
        || f.contains("about")
        || f.contains("approx")
        || f.contains("around")
        || f.contains("c.")
        || f.contains("ca.")
        || f.contains("ca ")
}

pub fn artwork_years(
    date_display: &str,
    begin: Option<i32>,
    end: Option<i32>,
    artist_birth: Option<i32>,
    artist_death: Option<i32>,
) -> (Option<i32>, Option<i32>, bool) {
    let circa = is_circa(date_display);
    let from_text = find_years(date_display);
    let lifespan = matches!(
        (artist_birth, artist_death, begin, end),
        (Some(b), Some(d), Some(bs), Some(es)) if bs == b && es == d
    );
    let range_ok = |bs: i32, es: i32| {
        (1250..=1955).contains(&bs)
            && (1250..=1955).contains(&es)
            && es >= bs
            && es - bs <= 80
            && !lifespan
    };

    if from_text.len() == 1 {
        let y = from_text[0];
        if let (Some(bs), Some(es)) = (begin, end) {
            if range_ok(bs, es) && es > bs && es - bs <= 15 && bs <= y && y <= es {
                return (Some(bs), Some(es), true);
            }
        }
        return (Some(y), Some(y), circa);
    }
    if from_text.len() >= 2 {
        let a = from_text[0];
        let b = *from_text.last().unwrap();
        if b >= a && b - a <= 80 {
            return (Some(a), Some(b), circa || a != b);
        }
    }
    if let (Some(bs), Some(es)) = (begin, end) {
        if range_ok(bs, es) {
            return (Some(bs), Some(es), circa || bs != es);
        }
    }
    (None, None, circa)
}

pub fn year_phrase(start: Option<i32>, end: Option<i32>, circa: bool) -> String {
    match (start, end) {
        (Some(a), Some(b)) if a == b && circa => format!("около {a} года"),
        (Some(a), Some(b)) if a == b => format!("{a} год"),
        (Some(a), Some(b)) if circa => format!("около {a}–{b}"),
        (Some(a), Some(b)) => format!("{a}–{b}"),
        (Some(a), None) if circa => format!("около {a} года"),
        (Some(a), None) => format!("{a} год"),
        _ => String::new(),
    }
}

pub fn medium_ru(en: &str) -> String {
    let l = fold(en);
    if l.is_empty() {
        return String::new();
    }
    let support = if l.contains("canvas") || l.contains("fabric") || l.contains("linen") {
        "холст"
    } else if l.contains("panel")
        || l.contains("wood")
        || l.contains("oak")
        || l.contains("poplar")
        || l.contains("walnut")
    {
        "дерево"
    } else if l.contains("copper") {
        "медь"
    } else if l.contains("paper") || l.contains("board") {
        "бумага"
    } else if l.contains("cardboard") {
        "картон"
    } else {
        ""
    };
    let binder = if l.contains("oil") {
        "масло"
    } else if l.contains("tempera") {
        "темпера"
    } else if l.contains("pastel") {
        "пастель"
    } else if l.contains("watercolor") || l.contains("watercolour") {
        "акварель"
    } else {
        ""
    };
    match (support, binder) {
        ("", "") => clean_ws(en),
        (s, "") => s.to_string(),
        ("", b) => b.to_string(),
        (s, b) => format!("{s}, {b}"),
    }
}

pub fn bad_medium(en: &str) -> bool {
    let l = fold(en);
    const BAD: &[&str] = &[
        "engraving",
        "etching",
        "lithograph",
        "woodcut",
        "bronze",
        "marble",
        "photograph",
        "porcelain",
        "ceramic",
        "terracotta",
        "ink on",
        "pen and",
        "chalk",
        "graphite",
        "silverpoint",
    ];
    BAD.iter().any(|b| l.contains(b))
}

pub fn uncertain_attribution(name: &str) -> bool {
    let l = fold(name);
    const BAD: &[&str] = &[
        "attributed to",
        "workshop of",
        "workshop",
        "(?)",
        "follower of",
        "followers of",
        "school of",
        "circle of",
        "imitator of",
        "manner of",
        "style of",
        "copy of",
        "copy after",
        "studio of",
        "and workshop",
        "and studio",
        "possibly",
        "probably by",
        "formerly attributed",
        "retouched by",
        "after ",
    ];
    BAD.iter().any(|b| l.contains(b))
}

pub fn bad_title(title: &str) -> bool {
    let l = fold(title);
    l.starts_with("copy ")
        || l.starts_with("after ")
        || l.contains("(after ")
        || l.contains("forgery")
        || l.contains("reproduction")
}

pub fn sql_quote(s: &str) -> String {
    let mut out = String::from("'");
    for ch in s.chars() {
        if ch == '\'' {
            out.push_str("''");
        } else if ch != '\0' {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

pub fn sql_opt_str(s: &str) -> String {
    if s.is_empty() {
        "NULL".to_string()
    } else {
        sql_quote(s)
    }
}

pub fn sql_opt_int(v: Option<i32>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "NULL".to_string(),
    }
}

pub fn sql_json(v: &serde_json::Value) -> String {
    format!("{}::jsonb", sql_quote(&v.to_string()))
}

pub fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn json_u32(v: &serde_json::Value) -> Option<u32> {
    if let Some(n) = v.as_u64() {
        return u32::try_from(n).ok();
    }
    if let Some(n) = v.as_i64() {
        return u32::try_from(n).ok();
    }
    if let Some(s) = v.as_str() {
        return s.trim().parse().ok();
    }
    if let Some(f) = v.as_f64() {
        if f >= 0.0 {
            return Some(f as u32);
        }
    }
    None
}

pub fn json_i32(v: &serde_json::Value) -> Option<i32> {
    if let Some(n) = v.as_i64() {
        return i32::try_from(n).ok();
    }
    if let Some(s) = v.as_str() {
        let t = s.trim();
        if t.is_empty() {
            return None;
        }
        return t.parse().ok();
    }
    None
}

pub fn json_id(v: &serde_json::Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        let t = s.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    if let Some(n) = v.as_i64() {
        return Some(n.to_string());
    }
    if let Some(n) = v.as_u64() {
        return Some(n.to_string());
    }
    None
}

pub fn word_count(s: &str) -> usize {
    s.split_whitespace().count()
}

pub fn slug_ascii(name: &str) -> String {
    let f = fold(name);
    let mut out = String::new();
    let mut dash = false;
    for ch in f.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

pub fn cache_key(s: &str) -> String {
    let mut h: u64 = 1469598103934665603;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    let safe: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(36)
        .collect();
    format!("{safe}-{h:x}")
}

pub fn qid_from_url(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    let idx = url.rfind("Q")?;
    let rest = &url[idx..];
    let qid: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    if qid.len() >= 2 && qid.starts_with('Q') && qid[1..].chars().all(|c| c.is_ascii_digit()) {
        Some(qid)
    } else {
        None
    }
}

pub fn pd_phrase(s: &str) -> bool {
    let f = fold(s);
    f.contains("cc0")
        || f.contains("creative commons zero")
        || f.contains("public domain")
        || f.contains("public-domain")
}

pub fn add_days(y: i32, m: u32, d: u32, mut add: i32) -> String {
    let mut y = y;
    let mut m = m;
    let mut d = d;
    while add > 0 {
        let dim = days_in_month(y, m);
        if d < dim {
            d += 1;
        } else {
            d = 1;
            m += 1;
            if m == 13 {
                m = 1;
                y += 1;
            }
        }
        add -= 1;
    }
    format!("{y:04}-{m:02}-{d:02}")
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if y % 400 == 0 || (y % 4 == 0 && y % 100 != 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

pub fn human_bytes(n: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

pub fn dir_size(path: &std::path::Path) -> u64 {
    let mut total = 0u64;
    let Ok(rd) = std::fs::read_dir(path) else {
        return 0;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total += dir_size(&p);
        } else if let Ok(meta) = entry.metadata() {
            total += meta.len();
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_is_stable_v5() {
        let a = uuid_v5("met:437998");
        let b = uuid_v5("met:437998");
        assert_eq!(a, b);
        assert_ne!(a, uuid_v5("aic:437998"));
        assert_eq!(a.get_version_num(), 5);
        assert_eq!(uuid_v5("genre:baroque"), uuid_v5("genre:baroque"));
    }

    #[test]
    fn normalize_yo_and_space() {
        assert_eq!(normalize_alias("  Ёлка   Мона  "), "елка мона");
        assert_eq!(normalize_alias("Van Gogh"), "van gogh");
    }

    #[test]
    fn years_prefer_display_over_lifespan() {
        let (a, b, circa) = artwork_years("1889", Some(1853), Some(1890), Some(1853), Some(1890));
        assert_eq!((a, b, circa), (Some(1889), Some(1889), false));
    }

    #[test]
    fn years_keep_short_range() {
        let (a, b, circa) = artwork_years("c. 1868–73", Some(1868), Some(1873), Some(1840), Some(1926));
        assert_eq!(a, Some(1868));
        assert_eq!(b, Some(1873));
        assert!(circa);
    }

    #[test]
    fn medium_oil_on_canvas() {
        assert_eq!(medium_ru("Oil on canvas"), "холст, масло");
        assert_eq!(medium_ru("oil on fabric"), "холст, масло");
    }

    #[test]
    fn calendar_crosses_december() {
        assert_eq!(add_days(2026, 11, 13, 0), "2026-11-13");
        assert_eq!(add_days(2026, 11, 13, 17), "2026-11-30");
        assert_eq!(add_days(2026, 11, 13, 18), "2026-12-01");
        assert_eq!(add_days(2026, 11, 13, 29), "2026-12-12");
    }
}
