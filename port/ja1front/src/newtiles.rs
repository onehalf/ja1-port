//! DAT\NEWTILES.DAT of a game folder (Insert #16131 part 2; written by tools/foldertables.py): the window (sight),
//! object-block and ground-visible bytes of the new map tiles, over the tables of JA.EXE. No file = the JA.EXE bytes.
//! Port only: the original game does not know this file.
use std::io;
use std::path::Path;

const MAGIC: &[u8] = b"JANT";
/// The object, 8 window bytes (directions 1..8), 8 object-block bytes (directions 1..8), the ground-visible byte.
const REC: usize = 18;
/// Sight and block tables hold the objects 0x37..0x82 (ai.md "Tile opacity", update.rs u_obj_block).
const FIRST: usize = 0x37;
const LAST: usize = 0x82;

pub struct NewTiles(Vec<u8>);

impl NewTiles {
    /// The file of the folder of `exe`; None when the folder has none, an error when it is damaged.
    pub fn of(exe: &str) -> io::Result<Option<NewTiles>> {
        let dir = Path::new(exe).parent().unwrap_or(Path::new("."));
        crate::iso::read_any_case(dir, "DAT\\NEWTILES.DAT").map(NewTiles::parse).transpose()
    }

    fn parse(b: Vec<u8>) -> io::Result<NewTiles> {
        let ok = b.strip_prefix(MAGIC).is_some_and(|r| {
            r.len() % REC == 0 && r.chunks(REC).all(|c| (FIRST..=LAST).contains(&(c[0] as usize)))
        });
        if ok {
            Ok(NewTiles(b))
        } else {
            Err(io::Error::new(io::ErrorKind::InvalidData, "DAT\\NEWTILES.DAT is damaged"))
        }
    }

    fn rows(&self) -> impl Iterator<Item = (usize, &[u8])> {
        self.0[MAGIC.len()..].chunks(REC).map(|c| (c[0] as usize, &c[1..]))
    }

    /// Sight and walk tables. The sight code reads window byte 8 x object + direction with directions 1..8 (sight.rs
    /// tile_opacity), so byte 8 x object + 0 is direction 8 of the object before: it stays. The same for byte 0 of a
    /// 9-byte block row (the side byte of the object before).
    pub fn world_tables(&self, window: &mut [u8], obj_block: &mut [u8]) {
        for (o, r) in self.rows() {
            window[8 * o + 1..8 * o + 9].copy_from_slice(&r[..8]);
            let at = 9 * (o - FIRST) + 1;
            obj_block[at..at + 8].copy_from_slice(&r[8..16]);
        }
    }

    /// The ground-visible table (tactical_map.md "Drawing order").
    pub fn ground_visible(&self, gv_t1: &mut [u8; 256]) {
        for (o, r) in self.rows() {
            gv_t1[o] = r[16];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(o: u8, win: u8, blk: u8, gv: u8) -> Vec<u8> {
        let mut r = vec![o];
        r.extend([win; 8]);
        r.extend([blk; 8]);
        r.push(gv);
        r
    }

    #[test]
    fn a_row_changes_only_its_own_object() {
        let n = NewTiles::parse([MAGIC, &rec(0x4F, 0, 0, 1), &rec(0x82, 3, 4, 0)].concat()).unwrap();
        let (mut w, mut b, mut g) = (vec![0x11u8; 2056], vec![2u8; 685], [7u8; 256]);
        n.world_tables(&mut w, &mut b);
        n.ground_visible(&mut g);
        for (i, v) in w.iter().enumerate() {
            assert_eq!(*v, match i.wrapping_sub(1) / 8 { 0x4F => 0, 0x82 => 3, _ => 0x11 }, "window {i}");
        }
        for (i, v) in b.iter().enumerate() {
            // directions 1..8 of object 0x4F and 0x82; the byte before them is the side byte of 0x4E / 0x81
            let own = |o: usize| (9 * (o - 0x37) + 1..9 * (o - 0x37) + 9).contains(&i);
            assert_eq!(*v, if own(0x4F) { 0 } else if own(0x82) { 4 } else { 2 }, "block {i}");
        }
        assert_eq!((g[0x4E], g[0x4F], g[0x82]), (7, 1, 0));
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        assert!(NewTiles::parse(MAGIC.to_vec()).is_ok());
        for bad in [b"".to_vec(), b"JANX".to_vec(), [MAGIC, &rec(0x4F, 0, 0, 1)[..17]].concat(),
                    [MAGIC, &rec(0x36, 0, 0, 1)].concat(), [MAGIC, &rec(0x83, 0, 0, 1)].concat()] {
            assert!(NewTiles::parse(bad).is_err());
        }
    }

    /// The real tables: no file in the folder = the JA.EXE bytes; with the file the world and the draw table change.
    #[test]
    fn applied_only_with_the_folder_file() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, src) = (root.join("rom/JA1.gog"), root.join("rom/JA.EXE"));
        let save = root.join("rom/__support/save/QICKSTRT.SAV");
        if !iso.exists() || !src.exists() || !save.exists() {
            return;
        }
        let bytes = std::fs::read(&src).unwrap();
        let jag = crate::iso::Iso::open(iso.to_str().unwrap()).unwrap().read("DAT/JAGGED.DAT").unwrap();
        let save = std::fs::read(save).unwrap();
        let base = std::env::temp_dir().join(format!("ja1_newtiles_{}", std::process::id()));
        for with in [false, true] {
            let dir = base.join(if with { "with" } else { "plain" });
            std::fs::create_dir_all(dir.join("dat")).unwrap();
            let exe = dir.join("JA.EXE");
            std::fs::write(&exe, &bytes).unwrap();
            if with {
                std::fs::write(dir.join("dat/newtiles.dat"), [MAGIC, &rec(0x4D, 0, 0, 1)].concat()).unwrap();
            }
            let exe = exe.to_str().unwrap();
            let gv = crate::data::ExeTables::load(exe).unwrap().gv_t1;
            let w = crate::world::World::from_parts(exe, &bytes, &jag, &save).unwrap();
            let g = crate::world::World::new_game(iso.to_str().unwrap(), exe, 0, 0).unwrap();
            let at = 9 * (0x4D - 0x37) + 1;
            for w in [&w, &g] {
                assert_eq!(w.window[8 * 0x4D + 1..8 * 0x4D + 9].iter().all(|&v| v == 0), with);
                assert_eq!(w.obj_block[at..at + 8].iter().all(|&v| v == 0), with);
                assert_eq!(w.obj_block[at - 1], bytes[902968 + at - 1]);
                assert_eq!(w.window[8 * 0x4E + 1..], bytes[903212 + 8 * 0x4E + 1..903212 + 2056]);
            }
            assert_eq!(gv[0x4D], with as u8);
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
