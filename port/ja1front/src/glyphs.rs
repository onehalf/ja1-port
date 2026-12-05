//! Font 0 extras for mod text only (Insert #14228 todo 1, #82 c14222 + c14223): `+ < > * ;` drawn in JA_SMALL.FNT's own
//! style (4 x 7 cell, ink + the baked shadow pixel to the right) and `%`, the #74 glyph (ink only: its users draw a
//! +1,+1 shadow pass). JA_SMALL.FNT has empty cells for `+ < > *` and a `%` (0x25) that reads as an X. 1.13b text never
//! reads this table: it keeps the sheet glyphs (render_diff stays byte-exact). Not 1.13b.

/// Width of every extra glyph (the sheet's font 0 cell).
pub const W: i32 = 4;

/// The glyphs: `#` = ink (sheet 0xFF), `o` = the baked shadow (sheet 0xFE), `.` = clear. Row 0 = the font's top row
/// (font 0 text draws one row above its y).
const EXTRA: [(u8, [&[u8; 4]; 7]); 7] = [
    (b'+', [b"....", b"....", b".#o.", b"###o", b".#o.", b"....", b"...."]),
    (b'<', [b"....", b"..#o", b".#o.", b"#o..", b".#o.", b"..#o", b"...."]),
    (b'>', [b"....", b"#o..", b".#o.", b"..#o", b".#o.", b"#o..", b"...."]),
    (b'*', [b"....", b"#o#o", b".#o.", b"###o", b".#o.", b"#o#o", b"...."]),
    // #76 Insert #14653: `;` (a colon with a tail) for the trait texts of the inventory tip ("Forgetful").
    (b';', [b"....", b"....", b".#o.", b"....", b".#o.", b"#o..", b"...."]),
    // #74 "Rules for the build" (moved from cursor.rs, one copy): the aim label and the #73 stat card rows.
    (b'%', [b"##..", b"##.#", b"...#", b"..#.", b".#..", b"#.##", b"..##"]),
    // #85 Insert #14588 item 6 (mock 7 c14579): the 5-row `%` of the item box stat band, in the font's own style.
    (BAND_PCT, [b"....", b"#o#o", b"..#o", b".#o.", b"#o..", b"#o#o", b"...."]),
];

/// The key of the band `%` (no text byte: the band draws it for `%`; the #74 tall glyph stays for the aim label and
/// #86).
pub const BAND_PCT: u8 = 0x80;

/// True when `ch` has an extra glyph.
pub fn has(ch: u8) -> bool {
    EXTRA.iter().any(|(c, _)| *c == ch)
}

/// The pixels (x, y, ink) of the extra glyph `ch`, (0, 0) = its top-left; ink false = the shadow pixel. Empty for a
/// character with no extra glyph.
pub fn pixels(ch: u8) -> impl Iterator<Item = (i32, i32, bool)> {
    let rows = EXTRA.iter().find(|(c, _)| *c == ch).map(|(_, r)| r);
    rows.into_iter().flat_map(|r| {
        r.iter().enumerate().flat_map(|(j, row)| {
            row.iter().enumerate().filter(|(_, &b)| b != b'.').map(move |(i, &b)| (i as i32, j as i32, b == b'#'))
        })
    })
}

/// The ink pixels (x, y) of the `%` glyph (the #74 / #73 users draw their own shadow pass).
pub fn pct_pixels() -> impl Iterator<Item = (i32, i32)> {
    pixels(b'%').filter(|p| p.2).map(|(x, y, _)| (x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(ch: u8) -> Vec<String> {
        let mut g = vec![vec![b'.'; 4]; 7];
        for (x, y, ink) in pixels(ch) {
            g[y as usize][x as usize] = if ink { b'#' } else { b'o' };
        }
        g.into_iter().map(|r| String::from_utf8(r).unwrap()).collect()
    }

    /// Insert #14228 proof: the glyph pixels as the #82 c14222 mock (and the #74 `%`).
    #[test]
    fn extra_glyph_pixels() {
        assert_eq!(picture(b'+'), ["....", "....", ".#o.", "###o", ".#o.", "....", "...."]);
        assert_eq!(picture(b'<'), ["....", "..#o", ".#o.", "#o..", ".#o.", "..#o", "...."]);
        assert_eq!(picture(b'>'), ["....", "#o..", ".#o.", "..#o", ".#o.", "#o..", "...."]);
        assert_eq!(picture(b'*'), ["....", "#o#o", ".#o.", "###o", ".#o.", "#o#o", "...."]);
        assert_eq!(picture(b';'), ["....", "....", ".#o.", "....", ".#o.", "#o..", "...."]);
        assert_eq!(picture(b'%'), ["##..", "##.#", "...#", "..#.", ".#..", "#.##", "..##"]);
        assert_eq!(pct_pixels().count(), 13);
        assert!(has(b'+') && has(b'%') && !has(b'A') && pixels(b'A').count() == 0);
    }
}
