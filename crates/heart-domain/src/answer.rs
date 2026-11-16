//! Typed author and title checks.
//!
//! Order: normalize, exact alias, length-aware edit distance, then token
//! overlap with a light Russian inflection fold. A gray-zone distance is
//! [`AnswerVerdict::Unclear`]. This crate never calls a model.
//!
//! [`normalize`] is a letter-by-letter key. «моне» and the Latin spelling of
//! those same letters (`mone`) meet. It is not an English-exonym converter:
//! `Monet` stays `monet` and should be stored as its own alias. Inflection
//! («моны лизы» → «Мона Лиза») happens inside [`match_answer`], and only for
//! phrases of two or more words, so «моне» does not collapse into «мона».

/// Outcome of a typed answer. `Unclear` is for a later model or a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnswerVerdict {
    Accept,
    Unclear,
    Reject,
}

const MAX_CHARS: usize = 256;

/// Lowercase, trim, collapse whitespace, turn hyphens into spaces, drop
/// punctuation and apostrophes, map ё→е, strip combining marks and common
/// Latin diacritics, then transliterate Russian Cyrillic to Latin.
///
/// The Cyrillic table is: аa бb вv гg дd ее ёe жzh зz иi йy кk лl мm нn оo
/// пp рr сs тt уu фf хh цts чch шsh щsch ъ(drop) ыy ь(drop) эe юyu яya.
/// Unmapped letters pass through.
pub fn normalize(input: &str) -> String {
    transliterate(&basic_fold(input))
}

/// Compare `input` to `aliases`.
///
/// 1. Exact normalized alias → [`AnswerVerdict::Accept`].
/// 2. A clearly small edit → Accept. Insertions, deletions, and adjacent
///    transpositions cost 1; a substitution costs 2. Words of 4–6 characters
///    accept a cost of 1 only, so Monet/Manet (one substitution) is Reject.
///    Longer phrases allow a slightly larger cost.
/// 3. Multi-word titles are compared token by token, including a light
///    Russian inflection fold (genitive, plural, and similar endings) so
///    «моны лизы» matches «Мона Лиза». Token order does not matter.
/// 4. A cost just outside the accept band → [`AnswerVerdict::Unclear`].
/// 5. Otherwise [`AnswerVerdict::Reject`].
///
/// Inputs longer than 256 characters are Reject. Empty input is Reject.
pub fn match_answer<A: AsRef<str>>(input: &str, aliases: &[A]) -> AnswerVerdict {
    if aliases.is_empty() || input.trim().is_empty() || input.chars().count() > MAX_CHARS {
        return AnswerVerdict::Reject;
    }
    let input_norm = normalize(input);
    if input_norm.is_empty() {
        return AnswerVerdict::Reject;
    }
    let input_fold = fold_tokens(input);
    let mut best_full: Option<AnswerVerdict> = None;
    let mut saw_unclear = false;

    for alias in aliases {
        let alias_ref = alias.as_ref();
        if alias_ref.chars().count() > MAX_CHARS {
            continue;
        }
        let alias_norm = normalize(alias_ref);
        if alias_norm.is_empty() {
            continue;
        }
        if alias_norm == input_norm {
            return AnswerVerdict::Accept;
        }
        if fold_bags_match(&input_fold, &fold_tokens(alias_ref)) {
            return AnswerVerdict::Accept;
        }
        if let Some(verdict) = token_verdict(&input_norm, &alias_norm) {
            match verdict {
                AnswerVerdict::Accept => return AnswerVerdict::Accept,
                AnswerVerdict::Unclear => saw_unclear = true,
                // Equal-length multi-word lookalikes (Claude Monet / Claude
                // Manet) must not be rescued by a looser full-string distance.
                AnswerVerdict::Reject => continue,
            }
        }
        let verdict = classify_pair(&input_norm, &alias_norm);
        best_full = Some(better(best_full, verdict));
    }

    if best_full == Some(AnswerVerdict::Accept) {
        AnswerVerdict::Accept
    } else if best_full == Some(AnswerVerdict::Unclear) || saw_unclear {
        AnswerVerdict::Unclear
    } else {
        AnswerVerdict::Reject
    }
}

fn better(current: Option<AnswerVerdict>, next: AnswerVerdict) -> AnswerVerdict {
    match (current, next) {
        (Some(AnswerVerdict::Accept), _) | (_, AnswerVerdict::Accept) => AnswerVerdict::Accept,
        (Some(AnswerVerdict::Unclear), _) | (_, AnswerVerdict::Unclear) => AnswerVerdict::Unclear,
        _ => AnswerVerdict::Reject,
    }
}

fn classify_pair(left: &str, right: &str) -> AnswerVerdict {
    let cost = edit_cost(left, right);
    let len = char_len(left).max(char_len(right));
    classify(cost, len)
}

fn classify(cost: usize, len: usize) -> AnswerVerdict {
    if cost == 0 {
        return AnswerVerdict::Accept;
    }
    let (accept_max, unclear_max) = match len {
        0..=3 => (0, 0),
        4..=6 => (1, 1),
        7..=9 => (1, 2),
        10..=16 => (2, 3),
        _ => (3, 4),
    };
    if cost <= accept_max {
        AnswerVerdict::Accept
    } else if cost <= unclear_max {
        AnswerVerdict::Unclear
    } else {
        AnswerVerdict::Reject
    }
}

fn token_verdict(input_norm: &str, alias_norm: &str) -> Option<AnswerVerdict> {
    let input = significant(input_norm);
    let alias = significant(alias_norm);
    if input.len() < 2 || alias.len() < 2 {
        return None;
    }
    if input.len() == alias.len() {
        return Some(match_tokens(&input, &alias));
    }
    if input.len().abs_diff(alias.len()) == 1 {
        let (small, large) = if input.len() < alias.len() {
            (&input, &alias)
        } else {
            (&alias, &input)
        };
        let coverage = match_tokens(small, large);
        return Some(match coverage {
            AnswerVerdict::Reject => AnswerVerdict::Reject,
            AnswerVerdict::Accept | AnswerVerdict::Unclear => AnswerVerdict::Unclear,
        });
    }
    Some(AnswerVerdict::Reject)
}

fn significant(normalized: &str) -> Vec<&str> {
    normalized
        .split_whitespace()
        .filter(|token| char_len(token) > 2)
        .collect()
}

fn match_tokens(input: &[&str], alias: &[&str]) -> AnswerVerdict {
    let mut used = vec![false; alias.len()];
    let mut unclear = 0usize;
    for token in input {
        let mut best: Option<(usize, AnswerVerdict, usize)> = None;
        for (index, other) in alias.iter().enumerate() {
            if used[index] {
                continue;
            }
            let cost = edit_cost(token, other);
            let verdict = classify(cost, char_len(token).max(char_len(other)));
            let take = match best {
                None => true,
                Some((_, prev, prev_cost)) => {
                    rank(verdict) < rank(prev) || (verdict == prev && cost < prev_cost)
                }
            };
            if take {
                best = Some((index, verdict, cost));
            }
        }
        let Some((index, verdict, _)) = best else {
            return AnswerVerdict::Reject;
        };
        if verdict == AnswerVerdict::Reject {
            return AnswerVerdict::Reject;
        }
        used[index] = true;
        if verdict == AnswerVerdict::Unclear {
            unclear += 1;
        }
    }
    if unclear == 0 {
        AnswerVerdict::Accept
    } else {
        AnswerVerdict::Unclear
    }
}

fn rank(verdict: AnswerVerdict) -> u8 {
    match verdict {
        AnswerVerdict::Accept => 0,
        AnswerVerdict::Unclear => 1,
        AnswerVerdict::Reject => 2,
    }
}

fn fold_tokens(input: &str) -> Vec<String> {
    basic_fold(input)
        .split_whitespace()
        .map(|token| transliterate(&stem_cyrillic(token)))
        .filter(|token| !token.is_empty())
        .collect()
}

fn fold_bags_match(left: &[String], right: &[String]) -> bool {
    if left.len() < 2 || left.len() != right.len() {
        return false;
    }
    let mut left = left.to_vec();
    let mut right = right.to_vec();
    left.sort();
    right.sort();
    left == right
}

fn stem_cyrillic(token: &str) -> String {
    if !token.chars().any(is_cyrillic) || char_len(token) < 4 {
        return token.to_string();
    }
    const ENDINGS: &[&str] = &[
        "ами", "ями", "ого", "его", "ому", "ему", "ах", "ях", "ов", "ев", "ей", "ий", "ый", "ой",
        "ая", "яя", "ое", "ее", "ые", "ие", "ых", "их", "ам", "ям", "ом", "ем", "ую", "юю", "а",
        "я", "ы", "и", "у", "ю", "е", "о",
    ];
    for ending in ENDINGS {
        if let Some(stem) = token.strip_suffix(ending) {
            if char_len(stem) >= 3 {
                return stem.to_string();
            }
        }
    }
    token.to_string()
}

fn basic_fold(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut spaced = true;
    for ch in input.chars() {
        if is_ignorable(ch) {
            continue;
        }
        for ch in ch.to_lowercase() {
            if is_ignorable(ch) {
                continue;
            }
            match map_char(ch) {
                Mapped::Skip => {}
                Mapped::Space => push_space(&mut out, &mut spaced),
                Mapped::One(ch) => {
                    out.push(ch);
                    spaced = false;
                }
                Mapped::Many(text) => {
                    out.push_str(text);
                    spaced = false;
                }
            }
        }
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out
}

fn transliterate(folded: &str) -> String {
    let mut out = String::with_capacity(folded.len());
    for ch in folded.chars() {
        match ch {
            'а' => out.push('a'),
            'б' => out.push('b'),
            'в' => out.push('v'),
            'г' => out.push('g'),
            'д' => out.push('d'),
            'е' | 'э' => out.push('e'),
            'ж' => out.push_str("zh"),
            'з' => out.push('z'),
            'и' => out.push('i'),
            'й' | 'ы' => out.push('y'),
            'к' => out.push('k'),
            'л' => out.push('l'),
            'м' => out.push('m'),
            'н' => out.push('n'),
            'о' => out.push('o'),
            'п' => out.push('p'),
            'р' => out.push('r'),
            'с' => out.push('s'),
            'т' => out.push('t'),
            'у' => out.push('u'),
            'ф' => out.push('f'),
            'х' => out.push('h'),
            'ц' => out.push_str("ts"),
            'ч' => out.push_str("ch"),
            'ш' => out.push_str("sh"),
            'щ' => out.push_str("sch"),
            'ъ' | 'ь' => {}
            'ю' => out.push_str("yu"),
            'я' => out.push_str("ya"),
            other => out.push(other),
        }
    }
    out
}

enum Mapped {
    Skip,
    Space,
    One(char),
    Many(&'static str),
}

fn map_char(ch: char) -> Mapped {
    if ch == 'ё' {
        return Mapped::One('е');
    }
    if is_apostrophe(ch) {
        return Mapped::Skip;
    }
    if is_hyphen(ch) || ch.is_whitespace() {
        return Mapped::Space;
    }
    if let Some(mapped) = latin_fold(ch) {
        return mapped;
    }
    if ch.is_alphabetic() || ch.is_ascii_digit() {
        Mapped::One(ch)
    } else {
        Mapped::Skip
    }
}

fn latin_fold(ch: char) -> Option<Mapped> {
    let one = |ch| Some(Mapped::One(ch));
    match ch {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => one('a'),
        'ç' | 'ć' | 'č' => one('c'),
        'ď' | 'đ' => one('d'),
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' => one('e'),
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => one('i'),
        'ñ' | 'ń' => one('n'),
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ø' => one('o'),
        'ù' | 'ú' | 'û' | 'ü' | 'ū' => one('u'),
        'ý' | 'ÿ' => one('y'),
        'š' | 'ś' => one('s'),
        'ž' | 'ź' | 'ż' => one('z'),
        'ł' => one('l'),
        'ğ' => one('g'),
        'ř' => one('r'),
        'ť' => one('t'),
        'æ' => Some(Mapped::Many("ae")),
        'œ' => Some(Mapped::Many("oe")),
        'ß' => Some(Mapped::Many("ss")),
        _ => None,
    }
}

fn push_space(out: &mut String, spaced: &mut bool) {
    if !*spaced {
        out.push(' ');
        *spaced = true;
    }
}

fn is_apostrophe(ch: char) -> bool {
    matches!(ch, '\'' | '’' | 'ʼ' | '`')
}

fn is_hyphen(ch: char) -> bool {
    matches!(ch, '-' | '_' | '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2212}')
}

fn is_ignorable(ch: char) -> bool {
    is_combining(ch) || matches!(ch, '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}')
}

fn is_combining(ch: char) -> bool {
    matches!(ch, '\u{0300}'..='\u{036f}' | '\u{0483}'..='\u{0489}')
}

fn is_cyrillic(ch: char) -> bool {
    matches!(ch, '\u{0400}'..='\u{04ff}')
}

fn char_len(text: &str) -> usize {
    text.chars().count()
}

/// Weighted Damerau-Levenshtein. Insertion, deletion, and one adjacent
/// transposition cost 1. A substitution costs 2, so a vowel swap in a short
/// name is not "clearly a typo".
fn edit_cost(left: &str, right: &str) -> usize {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    let n = left.len();
    let m = right.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }
    let mut prev2 = vec![0usize; m + 1];
    let mut prev = vec![0usize; m + 1];
    let mut curr = vec![0usize; m + 1];
    for (j, cell) in prev.iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        curr[0] = i;
        for j in 1..=m {
            let sub = if left[i - 1] == right[j - 1] { 0 } else { 2 };
            let mut best = prev[j - 1] + sub;
            best = best.min(prev[j] + 1);
            best = best.min(curr[j - 1] + 1);
            if i > 1 && j > 1 && left[i - 1] == right[j - 2] && left[i - 2] == right[j - 1] {
                best = best.min(prev2[j - 2] + 1);
            }
            curr[j] = best;
        }
        prev2.copy_from_slice(&prev);
        prev.copy_from_slice(&curr);
    }
    prev[m]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_folds_script_punctuation_and_yo() {
        assert_eq!(normalize("  Мона   Лиза! "), "mona liza");
        assert_eq!(normalize("Моне"), "mone");
        assert_eq!(normalize("mone"), normalize("Моне"));
        assert_eq!(normalize("Фёдор"), normalize("федор"));
        assert_eq!(normalize("Фёдор"), "fedor");
        assert_eq!(normalize("Cézanne"), "cezanne");
        assert_eq!(normalize("Van-Gogh"), "van gogh");
        assert_eq!(normalize("e\u{0301}"), "e");
        assert_eq!(normalize("«Мона Лиза»"), "mona liza");
        assert_eq!(normalize("O'Keeffe"), "okeeffe");
    }

    #[test]
    fn mona_lisa_inflection_and_monet_manet() {
        assert_eq!(
            match_answer("моны лизы", &["Мона Лиза"]),
            AnswerVerdict::Accept
        );
        assert_eq!(
            match_answer("мону лизу", &["Мона Лиза"]),
            AnswerVerdict::Accept
        );
        assert_ne!(normalize("моны лизы"), normalize("Мона Лиза"));
        assert_eq!(match_answer("mone", &["Моне"]), AnswerVerdict::Accept);
        assert_eq!(match_answer("Моне", &["mone"]), AnswerVerdict::Accept);
        assert_eq!(match_answer("Monet", &["Manet"]), AnswerVerdict::Reject);
        assert_eq!(match_answer("Manet", &["Monet"]), AnswerVerdict::Reject);
        assert_eq!(match_answer("Мане", &["Моне"]), AnswerVerdict::Reject);
        assert_eq!(match_answer("Моне", &["Мане"]), AnswerVerdict::Reject);
        assert_eq!(
            match_answer("Claude Monet", &["Edouard Manet"]),
            AnswerVerdict::Reject
        );
        assert_eq!(
            match_answer("Claude Monet", &["Claude Manet"]),
            AnswerVerdict::Reject
        );
        assert_eq!(match_answer("mnoet", &["Monet"]), AnswerVerdict::Accept);
        assert_eq!(match_answer("baroque", &["baraque"]), AnswerVerdict::Unclear);
    }

    #[test]
    fn fixture_of_at_least_500_rows_stays_inside_the_error_budget() {
        let mut exact = Vec::new();
        let mut typos = Vec::new();
        let mut negatives = Vec::new();

        for title in TITLES {
            exact.push(((*title).to_string(), vec![(*title).to_string()]));
            exact.push((title.to_uppercase(), vec![(*title).to_string()]));
            exact.push((format!("  {title}  "), vec![(*title).to_string()]));
            exact.push((
                title.split_whitespace().collect::<Vec<_>>().join("  "),
                vec![(*title).to_string()],
            ));
            exact.push((format!("{title}!"), vec![(*title).to_string()]));
            exact.push((format!("«{title}»"), vec![(*title).to_string()]));
            if title.contains(' ') {
                exact.push((title.replace(' ', "-"), vec![(*title).to_string()]));
            }
            if let Some(cyr) = latin_to_cyr(title) {
                exact.push((cyr, vec![(*title).to_string()]));
            }
            if let Some(typo) = mutate_longest(title, Typo::Delete) {
                typos.push((typo, vec![(*title).to_string()]));
            }
            if let Some(typo) = mutate_longest(title, Typo::Transpose) {
                typos.push((typo, vec![(*title).to_string()]));
            }
            if let Some(typo) = mutate_longest(title, Typo::Insert) {
                typos.push((typo, vec![(*title).to_string()]));
            }
        }

        exact.push(("моны лизы".into(), vec!["Мона Лиза".into()]));
        exact.push(("мону лизу".into(), vec!["Мона Лиза".into()]));
        exact.push(("моной лизой".into(), vec!["Мона Лиза".into()]));
        exact.push(("лиза мона".into(), vec!["Мона Лиза".into()]));
        exact.push(("Ван Гог".into(), vec!["ван гог".into()]));
        exact.push(("Ван-Гог".into(), vec!["Ван Гог".into()]));
        exact.push(("ван гога".into(), vec!["ван гог".into()]));
        exact.push(("Фёдор".into(), vec!["федор".into()]));
        exact.push(("Cézanne".into(), vec!["cezanne".into()]));
        exact.push(("mone".into(), vec!["Моне".into()]));
        exact.push(("Моне".into(), vec!["mone".into()]));
        exact.push(("mona liza".into(), vec!["мона лиза".into()]));

        for word in SHORT_NAMES {
            let Some(wrong) = vowel_swap(word) else { continue };
            negatives.push((wrong.clone(), vec![(*word).to_string()]));
            negatives.push(((*word).to_string(), vec![wrong]));
        }
        negatives.push(("Monet".into(), vec!["Manet".into()]));
        negatives.push(("Manet".into(), vec!["Monet".into()]));
        negatives.push(("Мане".into(), vec!["Моне".into()]));
        negatives.push(("Моне".into(), vec!["Мане".into()]));
        negatives.push(("Claude Monet".into(), vec!["Claude Manet".into()]));
        negatives.push(("Claude Manet".into(), vec!["Claude Monet".into()]));
        negatives.push(("Edouard Manet".into(), vec!["Claude Monet".into()]));
        negatives.push(("Vincent van Gogh".into(), vec!["Vincent van Eyck".into()]));
        for (index, title) in TITLES.iter().enumerate() {
            let other = TITLES[(index + 17) % TITLES.len()];
            if *title != other {
                negatives.push(((*title).to_string(), vec![other.to_string()]));
            }
        }

        let total = exact.len() + typos.len() + negatives.len();
        assert!(total >= 500, "fixture has {total} rows");

        let mut exact_misses = Vec::new();
        for (input, aliases) in &exact {
            if match_answer(input, aliases) != AnswerVerdict::Accept {
                exact_misses.push(input.clone());
            }
        }
        assert!(
            exact_misses.is_empty(),
            "exact/inflection/script misses: {exact_misses:?}"
        );

        let mut typo_rejects = 0usize;
        let mut typo_examples = Vec::new();
        for (input, aliases) in &typos {
            if match_answer(input, aliases) == AnswerVerdict::Reject {
                typo_rejects += 1;
                if typo_examples.len() < 12 {
                    typo_examples.push(format!("{input} vs {}", aliases[0]));
                }
            }
        }
        let typo_rate = typo_rejects as f64 / typos.len() as f64;
        assert!(
            typo_rate <= 0.03,
            "false rejects {:.2}% ({typo_rejects}/{}) examples {typo_examples:?}",
            typo_rate * 100.0,
            typos.len()
        );

        let mut false_accepts = Vec::new();
        for (input, aliases) in &negatives {
            if match_answer(input, aliases) == AnswerVerdict::Accept {
                false_accepts.push(format!("{input} vs {}", aliases[0]));
            }
        }
        assert!(
            false_accepts.is_empty(),
            "false accepts: {false_accepts:?}"
        );
        assert_eq!(match_answer("Monet", &["Manet"]), AnswerVerdict::Reject);
        assert_eq!(match_answer("Manet", &["Monet"]), AnswerVerdict::Reject);
    }

    const TITLES: &[&str] = &[
        "mona liza",
        "claude monet",
        "vincent van gogh",
        "the starry night",
        "girl with a pearl earring",
        "the birth of venus",
        "the night watch",
        "water lilies",
        "impression sunrise",
        "the persistence of memory",
        "american gothic",
        "the scream",
        "guernica",
        "the last supper",
        "creation of adam",
        "the kiss",
        "wanderer above the sea of fog",
        "liberty leading the people",
        "sunday on la grande jatte",
        "garden of earthly delights",
        "las meninas",
        "the swing",
        "olympia",
        "luncheon on the grass",
        "ballet rehearsal",
        "the sleeping gypsy",
        "composition viii",
        "black square",
        "the dance",
        "where do we come from",
        "lady with an ermine",
        "the hay wain",
        "rain steam and speed",
        "the fighting temeraire",
        "arrangement in grey and black",
        "nocturne in black and gold",
        "the third of may",
        "saturn devouring his son",
        "the school of athens",
        "the primavera",
        "portrait of adele bloch bauer",
        "almond blossom",
        "wheatfield with crows",
        "cafe terrace at night",
        "the potato eaters",
        "bedroom in arles",
        "the night cafe",
        "sunflowers",
        "irises",
        "starry night over the rhone",
        "women in the garden",
        "bar at the folies bergere",
        "the fifer",
        "the balcony",
        "luncheon of the boating party",
        "self portrait with bandaged ear",
        "the umbrella",
        "dance at le moulin de la galette",
        "a wheat field",
    ];

    const SHORT_NAMES: &[&str] = &[
        "monet", "manet", "degas", "klimt", "goya", "munch", "ernst", "klee", "leger", "braque",
        "corot", "seurat", "sisley", "renoir", "millet", "hopper", "hals", "durer",
    ];

    enum Typo {
        Delete,
        Transpose,
        Insert,
    }

    fn mutate_longest(title: &str, kind: Typo) -> Option<String> {
        let tokens: Vec<&str> = title.split_whitespace().collect();
        let (index, token) = tokens
            .iter()
            .enumerate()
            .max_by_key(|(_, token)| token.chars().count())?;
        if token.chars().count() < 4 {
            return None;
        }
        let mutated = mutate_word(token, kind)?;
        let mut owned: Vec<String> = tokens.iter().map(|token| (*token).to_string()).collect();
        owned[index] = mutated;
        Some(owned.join(" "))
    }

    fn mutate_word(word: &str, kind: Typo) -> Option<String> {
        let chars: Vec<char> = word.chars().collect();
        if chars.len() < 4 {
            return None;
        }
        let mid = chars.len() / 2;
        let mut out = chars.clone();
        match kind {
            Typo::Delete => {
                out.remove(mid);
            }
            Typo::Transpose => {
                out.swap(mid - 1, mid);
            }
            Typo::Insert => {
                out.insert(mid, 'x');
            }
        }
        Some(out.into_iter().collect())
    }

    fn vowel_swap(word: &str) -> Option<String> {
        let mut chars: Vec<char> = word.chars().collect();
        for ch in &mut chars {
            if matches!(*ch, 'a' | 'e' | 'i' | 'o' | 'u') {
                *ch = if *ch == 'a' { 'o' } else { 'a' };
                return Some(chars.into_iter().collect());
            }
        }
        None
    }

    fn latin_to_cyr(text: &str) -> Option<String> {
        let mut out = String::new();
        for ch in text.chars() {
            let mapped = match ch {
                'a' => 'а',
                'b' => 'б',
                'v' => 'в',
                'g' => 'г',
                'd' => 'д',
                'e' => 'е',
                'z' => 'з',
                'i' => 'и',
                'k' => 'к',
                'l' => 'л',
                'm' => 'м',
                'n' => 'н',
                'o' => 'о',
                'p' => 'п',
                'r' => 'р',
                's' => 'с',
                't' => 'т',
                'u' => 'у',
                'f' => 'ф',
                'h' => 'х',
                'y' => 'ы',
                ' ' => ' ',
                _ => return None,
            };
            out.push(mapped);
        }
        Some(out)
    }
}
