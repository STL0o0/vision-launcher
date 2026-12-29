//! How text is cut into the words that are looked for, as Lucene's English filters do it.

/// A letter without its accent, and in lower case.
pub(crate) fn plain(c: char, out: &mut String) {
    for c in c.to_lowercase() {
        out.push_str(match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => "a",
            'æ' => "ae",
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
            'ď' | 'đ' | 'ð' => "d",
            'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
            'ĥ' | 'ħ' => "h",
            'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
            'ĺ' | 'ļ' | 'ľ' | 'ł' => "l",
            'ñ' | 'ń' | 'ņ' | 'ň' => "n",
            'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
            'œ' => "oe",
            'ŕ' | 'ŗ' | 'ř' => "r",
            'ś' | 'ŝ' | 'ş' | 'š' => "s",
            'ß' => "ss",
            'ţ' | 'ť' | 'ŧ' => "t",
            'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
            'ŵ' => "w",
            'ý' | 'ÿ' | 'ŷ' => "y",
            'ź' | 'ż' | 'ž' => "z",
            c => {
                out.push(c);
                continue;
            }
        });
    }
}

/// Lower case, without accents, a possessive or a plural's s.
fn stem(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    word.chars().for_each(|c| plain(c, &mut out));
    for end in ["'s", "’s"] {
        if let Some(short) = out.strip_suffix(end) {
            out.truncate(short.len());
        }
    }
    let b = out.as_bytes();
    let n = b.len();
    if n < 3 || b[n - 1] != b's' || matches!(b[n - 2], b'u' | b's') {
        return out;
    }
    if b[n - 2] == b'e' {
        if n > 3 && b[n - 3] == b'i' && !matches!(b[n - 4], b'a' | b'e') {
            out.truncate(n - 3);
            out.push('y');
            return out;
        }
        if matches!(b[n - 3], b'i' | b'a' | b'o' | b'e') {
            return out;
        }
    }
    out.truncate(n - 1);
    out
}

/// The words between spaces and punctuation, each with where it ends in `text`. A dot, an
/// apostrophe or an underscore within a word is part of it.
fn raw(text: &str) -> Vec<(&str, usize)> {
    let mut out = Vec::new();
    let mut from = None;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next = chars.peek().is_some_and(|(_, c)| c.is_alphanumeric());
        let inside = c.is_alphanumeric()
            || c == '_'
            || from.is_some() && next && matches!(c, '.' | '\'' | '’');
        match from {
            None if inside => from = Some(i),
            Some(start) if !inside => {
                out.push((&text[start..i], i));
                from = None;
            }
            _ => {}
        }
    }
    if let Some(start) = from {
        out.push((&text[start..], text.len()));
    }
    out
}

/// The parts of a joined name: "OverflowParticles2" is three.
fn parts(word: &str) -> Vec<&str> {
    let word = word.strip_suffix("'s").unwrap_or(word);
    let mut out = Vec::new();
    let mut from = 0;
    let mut last: Option<char> = None;
    for (i, c) in word.char_indices() {
        let cut = !c.is_alphanumeric()
            || last.is_some_and(|l| {
                !l.is_alphanumeric()
                    || l.is_lowercase() && c.is_uppercase()
                    || l.is_numeric() != c.is_numeric()
            });
        // "HUDEditor": the last capital begins the next word.
        let next_low = word[i + c.len_utf8()..].chars().next();
        let upper = last.is_some_and(char::is_uppercase)
            && c.is_uppercase()
            && next_low.is_some_and(char::is_lowercase);
        if (cut || upper) && from < i {
            out.push(&word[from..i]);
            from = i;
        }
        if !c.is_alphanumeric() {
            from = i + c.len_utf8();
        }
        last = Some(c);
    }
    if from < word.len() {
        out.push(&word[from..]);
    }
    out
}

/// The words of a text to find something in, each with its position: joined names whole and in
/// their parts.
pub(crate) fn cut(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    for (word, _) in raw(text) {
        let parts = parts(word);
        out.push((stem(word), at));
        if parts.len() > 1 {
            for (i, part) in parts.iter().enumerate() {
                out.push((stem(part), at + i));
            }
        }
        at += parts.len().max(1);
    }
    out
}

/// Neighbouring parts of joined names put together, for "hurtcam" to find "BetterHurtCam".
pub(crate) fn joins(text: &str) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for (word, _) in raw(text) {
        let parts = parts(word);
        for end in 1..parts.len() {
            // All of them are the whole name, which is there already.
            for from in usize::from(end + 1 == parts.len())..end {
                out.push((stem(&parts[from..=end].concat()), out.len()));
            }
        }
    }
    out
}

/// The words of a query, and whether the last may not be finished.
pub(crate) fn query(text: &str) -> (Vec<String>, bool) {
    let words = raw(text);
    let open = words.last().is_some_and(|(_, end)| *end == text.len());
    (words.iter().map(|(w, _)| stem(w)).collect(), open)
}

/// A title as it is typed.
pub(crate) fn key(title: &str) -> String {
    let words: Vec<&str> = title.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// Whether two words are at most one letter apart: one changed, added, left out or swapped with
/// its neighbour.
pub(crate) fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[same..], &b[same..]);
    if a.is_empty() || b.is_empty() {
        return true;
    }
    a[1..] == b[1..]
        || a[1..] == *b
        || *a == b[1..]
        || a.len() > 1 && b.len() > 1 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..]
}
