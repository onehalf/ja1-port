//! Port fix P26 (Insert #14831 + #14836, issue #2 row 71): spelling faults in the quote text of 1.13b.
//! Ivan (profile 18) has 30 Russian rows with wrong letters (one byte for both Ч and Ш, Latin R for Г/Я, Я for Э,
//! П/Л and М/Н/П swaps, a doubled phrase, a stray "!", a split word); five English rows have a doubled word or a
//! misspelt word. With P26 on, `aim::edt` puts the fixed text into the record at file load (before the dg_voices
//! overlay, so a Deadly Games pick still wins). Text only: the voices do not change. Every surface that shows these
//! rows (speech box, A.I.M. reply box, intro caption) draws with font 2, which has the Cyrillic glyphs.

/// Ivan's rows: (category, record of 200 bytes, the decoded text). Cyrillic letters encode with [`encode`].
const IVAN: [(&str, usize, &str); 30] = [
    ("AIM", 257, "\"Я ЗНАЮ ДОСТАТОЧНО АНГЛИЙСКИЙ, ЧТОБЫ ПОНЯТЬ ЧТО ТЫ ВЫГНАЛ MEMBER! ТЫ ХОЧЕШЬ МЕНЯ НАНЯТЬ? ЭТО ТЕБЕ ОБОЙДЕТСЯ В ДВА РАЗА ДОРОЖЕ.\""),
    ("AIM", 262, "\"ХОРОШО, Я БУДУ РАБОТАТЬ НА ТЕБЯ, ПРОКЛЯТЫЙ КАПИТАЛИСТ.\""),
    ("AIM", 263, "\"ДАЖЕ ЕСЛИ ТЫ МНЕ ЗАПЛАТИШЬ В ТРИ РАЗА БОЛЬШЕ Я СОМНЕВАЮСЬ ЧТО Я ВЕРНУСЬ НА ТЕБЯ РАБОТАТЬ!\""),
    ("DAY", 594, "\"Я ВИЖУ ПРОТИВНИКА. МЕНЯ ОН НЕ ВИДИТ.\""),
    ("DAY", 597, "\"Я ВИЖУ ЧТО-ТО.\""),
    ("DAY", 598, "\"ЭТО МОЖЕТ БЫТЬ ЗАПАДНЯ.\""),
    ("DAY", 599, "\"У МЕНЯ КОНЧИЛИСЬ БОЕПРИПАСЫ.\""),
    ("DAY", 600, "\"МНЕ ОЧЕНЬ ПОВЕЗЛО В ЭТОЙ СИТУАЦИИ.\""),
    ("DAY", 602, "\"А... ЗНАЧИТ НА ЗАПАДЕ ЭТО ДЕЛАЕТСЯ ТАКИМ ОБРАЗОМ.\""),
    ("DAY", 603, "\"Я НЕ МОГУ ДВИГАТЬСЯ... МОИ НОГИ НЕ ПОДЧИНЯЮТСЯ!\""),
    ("DAY", 605, "\"ЛЮДИ САНТИНО УБИЛИ АМЕРИКАНСКОГО ДОКТОРА! НАВЕРНО УСЛЫШАЛИ НАШЕ ПРИБЛИЖЕНИЕ.\""),
    ("DAY", 606, "\"МЫ ИМ ОТПЛАТИМ ЗА ЭТО.\""),
    ("DAY", 611, "\"ПЕРЕД ТЕМ КАК МЫ УЙДЕМ ОТСЮДА, МЫ ДОЛЖНЫ ПОЗАБОТИТЬСЯ О РАНЕНЫХ.\""),
    ("DAY", 613, "\"ЭТО МИНА-ЛОВУШКА.\""),
    ("DAY", 614, "\"ОНИ БРОСИЛИ ТЕЛО АМЕРИКАНСКОГО ДОКТОРА ЗДЕСЬ. СКОРЕЙ ВСЕГО НЕСКОЛЬКО ДНЕЙ ТОМУ НАЗАД.\""),
    ("DAY", 615, "\"КАЖЕТСЯ ЧТО-ТО ЕСТЬ В КАРМАНЕ.\""),
    ("DAY", 616, "\"ЭТА МЕСТНОСТЬ ДОЛЖНА БЫТЬ СЕЙЧАС БЕЗОПАСНА!\""),
    ("DAY", 617, "\"Я НЕ МОГУ ЭТО ОТКРЫТЬ.\""),
    ("DAY", 621, "\"Я НАШЕЛ FALLOW ДЕРЕВО.\""),
    ("DAY", 622, "\"ОН ГОВОРИТ СЕРЬЁЗНО! ОНО СЕЙЧАС ВЗОРВЁТСЯ!\""),
    ("DAY", 623, "\"Я ГОРЖУСЬ РАБОТОЙ КОТОРУЮ МЫ ЗДЕСЬ СОВЕРШИЛИ!\""),
    ("DAY", 625, "\"ДЕНЬ ПОДХОДИТ К КОНЦУ. НУЖНО БЛАГОПОЛУЧНО ВЕРНУТЬСЯ ОБРАТНО.\""),
    ("DAY", 626, "\"БУДЕТ ЛУЧШЕ ЕСЛИ МЫ ВЕРНЁМ ЭТО СЕЙЧАС-ЖЕ.\""),
    ("PST", 270, "\"Я ВПОЛНЕ УДОВЛЕТВОРЁН ТЕМ ЧТО Я ВИЖУ, ЧТОБ ОЖИДАТЬ КАКОЙ-ТО ОПЛАТЫ ОТ ТЕБЯ, КРЕТИН!\""),
    ("PST", 271, "\"Я НЕ ХОЧУ ИСПЫТЫВАТЬ ЗДЕСЬ СУДЬБУ! НЕВОЗМОЖНО БЫТЬ ВОЗЛЕ Metavira, КУДА НЕ ПОВЕРНЁШЬСЯ ВЕЗДЕ ТРУПЫ.\""),
    ("PST", 272, "\"ЭТО ОЧЕНЬ ПРИЯТНО ПОГОВОРИТЬ С ЧЕЛОВЕКОМ КОТОРЫЙ ПОНИМАЕТ О ЧЕМ Я ГОВОРЮ! МЕЖДУ НАМИ, Я УХОЖУ ТАК КАК ЗДЕСЬ НИКТО НЕ ЗАДЕРЖИВАЕТСЯ НАДОЛГО.\""),
    ("PST", 273, "\"Я ПОЛАГАЮ ЧТО ВСЕ ПОЛИТИЧЕСКИЕ СИСТЕМЫ ИМЕЮТ КАКУЮ-ТО ОТРИЦАТЕЛЬНУЮ ЧАСТЬ.\""),
    ("PST", 274, "\"КАНАДЦЫ ТОЛЬКО ДУМАЮТ ЧТО ОНИ УМЕЮТ ИГРАТЬ В ХОКЕЙ!\""),
    ("PST", 282, "\"СЕГОДНЯ Я УЗНАЛ БОЛЬШЕ О КАПИТАЛИЗМЕ, ЧЕМ ТЫ КОГДА-ЛИБО БУДЕШЬ ЗНАТЬ.\""),
    ("PST", 283, "\"БОЖЕ... Я ОБОЖАЮ ЭТУ СИСТЕМУ.\""),
];

/// The English rows: (category, record, old words, new words); the rest of the row stays byte for byte.
const ENGLISH: [(&str, usize, &str, &str); 5] = [
    ("AIM", 25, "you you owe", "you owe"),
    ("PST", 740, "the the mother", "the mother"),
    ("DAY", 1725, "trespresses", "trespasses"),
    ("PST", 315, "fledging", "fledgling"),
    ("INT", 53, "jounals", "journals"),
];

/// The Russian letters of font 2 that are no Latin look-alikes: 8 in the cells of ASCII signs, 13 from 0x7F up.
const LOW: [(char, u8); 8] = [('Б', b'@'), ('Г', b'*'), ('Д', b'['), ('Ё', b']'), ('Ж', b'{'), ('З', b'|'), ('И', b'}'), ('Й', b'~')];
const HIGH: &str = "ЛПФЦЧШЩЬЫЪЭЮЯ";

/// Font 2 (`JA_BIG.FNT`) byte of a letter, before the +1 store: Latin look-alikes, then 0x40.. and 0x7F..0x8B.
fn glyph(c: char) -> Option<u8> {
    const LATIN: [(char, u8); 12] = [('А', b'A'), ('В', b'B'), ('Е', b'E'), ('К', b'K'), ('М', b'M'), ('Н', b'H'),
        ('О', b'O'), ('Р', b'P'), ('С', b'C'), ('Т', b'T'), ('У', b'Y'), ('Х', b'X')];
    if c.is_ascii() {
        return Some(c as u8);
    }
    LATIN.iter().chain(LOW.iter()).find(|(k, _)| *k == c).map(|&(_, b)| b)
        .or_else(|| HIGH.chars().position(|k| k == c).map(|i| 0x7F + i as u8))
}

/// The decoded game bytes of `text` (None when a letter has no glyph).
pub fn encode(text: &str) -> Option<Vec<u8>> {
    text.chars().map(glyph).collect()
}

/// The game bytes of a Russian quote as text (the inverse of [`encode`]; the Latin look-alikes stay Latin): font 0 has no
/// cells for these letters, so the event log draws them from glyphs.rs.
pub fn letters(text: &[u8]) -> String {
    text.iter().map(|&b| LOW.iter().find(|(_, x)| *x == b).map(|e| e.0)
        .or_else(|| HIGH.chars().nth((b as usize).checked_sub(0x7F)?)).unwrap_or(b as char)).collect()
}

/// The +1 store of the EDT files (a space stays a space).
fn store(b: u8) -> u8 {
    if b == b' ' { b } else { b.wrapping_add(1) }
}

fn cat_of(name: &str) -> Option<&'static str> {
    ["AIM", "DAY", "PST", "INT"].into_iter().find(|c| name.eq_ignore_ascii_case(&format!("{}QUOTE.EDT", c)))
}

/// Write decoded `text` into record `r` of `data`: the stored bytes, the old row's trailing spaces, then a 0. The bytes
/// after the 0 stay. A row that would not fit in 199 bytes is left as it is.
fn put(data: &mut [u8], r: usize, text: &[u8]) {
    let Some(rec) = data.get_mut(200 * r..200 * r + 200) else { return };
    let old = crate::aim::decode(rec);
    let tail = old.len() - old.iter().rposition(|&b| b != b' ').map_or(0, |i| i + 1);
    if text.len() + tail >= 200 {
        return;
    }
    for (k, &b) in text.iter().chain(std::iter::repeat(&b' ').take(tail)).enumerate() {
        rec[k] = store(b);
    }
    rec[text.len() + tail] = 0;
}

/// P26 on file `name` (the raw bytes of an EDT file); no change when `on` is false or the file has no fixed row.
pub fn apply(name: &str, data: &mut [u8], on: bool) {
    let Some(cat) = cat_of(name).filter(|_| on) else { return };
    for &(_, r, t) in IVAN.iter().filter(|e| e.0 == cat) {
        if let Some(t) = encode(t) {
            put(data, r, &t);
        }
    }
    for &(_, r, old, new) in ENGLISH.iter().filter(|e| e.0 == cat) {
        let Some(rec) = data.get(200 * r..200 * r + 200) else { continue };
        let d = crate::aim::decode(rec);
        if let Some(at) = d.windows(old.len()).position(|w| w == old.as_bytes()) {
            let mut t = d[..at].to_vec();
            t.extend_from_slice(new.as_bytes());
            t.extend_from_slice(&d[at + old.len()..]);
            let n = t.iter().rposition(|&b| b != b' ').map_or(0, |i| i + 1);
            put(data, r, &t[..n]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> Option<(String, String)> {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let (iso, exe) = (format!("{}/rom/JA1.gog", root), format!("{}/build/game113b/JA.EXE", root));
        (std::path::Path::new(&iso).exists() && std::path::Path::new(&exe).exists()).then_some((iso, exe))
    }

    /// Mutant hardening (2026-11-30): the glyph table (ASCII as is, Latin look-alikes, the low and high rows, no glyph =
    /// None) and `put` (the old row's trailing spaces stay after the new text, then a 0; a row past 199 bytes stays).
    #[test]
    fn glyphs_and_put_keep_the_tail() {
        assert_eq!(encode("Ab 1"), Some(b"Ab 1".to_vec()));
        assert_eq!(encode("АБЛЯХЙ"), Some(vec![b'A', b'@', 0x7F, 0x7F + 12, b'X', b'~']));
        assert_eq!(encode("AΩ"), None);
        let mut data = vec![0xAAu8; 400];
        let old: Vec<u8> = b"AB   ".iter().map(|&b| store(b)).collect();
        data[200..205].copy_from_slice(&old);
        data[205] = 0;
        put(&mut data, 1, b"XYZ");
        assert_eq!(&data[200..207], &[store(b'X'), store(b'Y'), store(b'Z'), b' ', b' ', b' ', 0]);
        assert_eq!(data[207], 0xAA, "the bytes after the 0 stay");
        assert_eq!(&data[..200], &[0xAA; 200][..]);
        let before = data.clone();
        put(&mut data, 1, &[b'Q'; 197]);
        assert_eq!(data, before, "197 + 3 spaces = 200: no room for the 0");
        put(&mut data, 1, &[b'Q'; 196]);
        assert_eq!((data[200 + 195], data[200 + 199]), (store(b'Q'), 0));
    }

    #[test]
    fn every_ivan_row_has_font_2_glyphs_and_fits() {
        let Some((iso, exe)) = files() else { return };
        let d = crate::panel::panel_data(&iso, &exe).expect("panel data");
        for &(c, r, t) in IVAN.iter() {
            let b = encode(t).unwrap_or_else(|| panic!("{} {}: a letter with no glyph", c, r));
            assert!(b.len() < 199, "{} {} too long", c, r);
            for &x in &b {
                assert!((0x20..=0x8B).contains(&x), "{} {}: byte {:#x}", c, r, x);
                assert!(x == b' ' || d.fonts[2].widths[x as usize - 0x20] > 0, "{} {}: byte {:#x} has width 0", c, r, x);
            }
        }
        assert!(IVAN.iter().any(|e| e.0 == "AIM" && e.1 == 257 && e.2.contains("MEMBER")));
    }

    #[test]
    fn p26_fixes_only_its_rows() {
        let Some((_, exe)) = files() else { return };
        let dir = std::path::Path::new(&exe).parent().unwrap().join("EDT");
        for cat in ["AIM", "DAY", "PST", "INT"] {
            let name = format!("{}QUOTE.EDT", cat);
            let raw = std::fs::read(dir.join(&name)).expect("edt");
            let mut off = raw.clone();
            apply(&name, &mut off, false);
            assert_eq!(off, raw, "{}: P26 off changes the file", cat);
            let mut on = raw.clone();
            apply(&name, &mut on, true);
            let mut fixed = 0;
            for r in 0..raw.len() / 200 {
                let (a, b) = (crate::aim::decode(&raw[200 * r..200 * r + 200]), crate::aim::decode(&on[200 * r..200 * r + 200]));
                let tail = |v: &[u8]| v.len() - v.iter().rposition(|&x| x != b' ').map_or(0, |i| i + 1);
                if let Some(&(_, _, t)) = IVAN.iter().find(|e| e.0 == cat && e.1 == r) {
                    let mut want = encode(t).unwrap();
                    want.extend(std::iter::repeat(b' ').take(tail(&a)));
                    assert_eq!(b, want, "{} {}", cat, r);
                    fixed += 1;
                } else if let Some(&(_, _, o, n)) = ENGLISH.iter().find(|e| e.0 == cat && e.1 == r) {
                    let s = String::from_utf8_lossy(&a).replace(o, n);
                    assert_eq!(String::from_utf8_lossy(&b), s, "{} {}", cat, r);
                    assert_ne!(a, b, "{} {} unchanged", cat, r);
                    fixed += 1;
                } else {
                    assert_eq!(a, b, "{} {} changed", cat, r);
                    assert_eq!(raw[200 * r..200 * r + 200], on[200 * r..200 * r + 200], "{} {} bytes", cat, r);
                }
            }
            let want = IVAN.iter().filter(|e| e.0 == cat).count() + ENGLISH.iter().filter(|e| e.0 == cat).count();
            assert_eq!(fixed, want, "{}", cat);
        }
    }

    #[test]
    fn ivan_rows_are_the_rows_of_profile_18() {
        // AIM 14 rows, DAY 33 rows, PST 15 rows per merc.
        for &(c, r, _) in IVAN.iter() {
            let per = match c { "AIM" => 14, "DAY" => 33, _ => 15 };
            assert_eq!(r / per, 18, "{} {}", c, r);
        }
    }
}
