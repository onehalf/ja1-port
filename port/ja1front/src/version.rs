//! Insert #14698 B1: which game version the game folder holds, by SHA-256 of JA.EXE, DAT/XRA.DAT and DAT/QUESTS.DAT.
//! 1.13b (GOG 1.13 + the official 1.13b patch files) is the target. A plain GOG 1.13 folder plays the same game
//! (Insert #14729): `fix113b` puts the 1.13b bytes into its XRA.DAT (4 bytes) and QUESTS.DAT (204 bytes) as they are
//! read. An unknown JA.EXE is refused (the port reads tables from JA.EXE at fixed offsets). No patch file ships here.

use std::path::Path;

const EXE_113B: &str = "043a87f6806a3d3f48152d2f1492d404c5d6304255703b8c82e2b4d743a9f5d0";
const EXE_113: &str = "93c51ff785d228c31837cd8048319a9a7e01e13e7cb06af62c0be61476559fe6";
const XRA_113B: &str = "a32d6cf7f3bc6f568ff82cc118f3d3c88cf966f3afb31d0b3b12cc15c20ae87e";
const QUESTS_113B: &str = "39b35f8c9d4523a5bc53c6a0701bef762059ad8de34a8c7fdf9fd5b0261d875b";

#[derive(Debug, PartialEq, Eq)]
pub enum Version {
    /// GOG 1.13 + the 1.13b patch files: no change.
    B113b,
    /// A JA.EXE of 1.13 or 1.13b, but the patch files are not all there: the game starts with the 1.13b data fix
    /// (`fix113b`, as the files are read).
    Gog113,
    /// Any other JA.EXE (or none): the start is refused with this text.
    Unknown(String),
}

fn sha(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|b| crate::record::sha256(&b).iter().map(|x| format!("{:02x}", x)).collect())
}

/// The version of the game folder that holds `exe`.
pub fn check(exe: &Path) -> Version {
    let e = sha(exe);
    match e.as_deref() {
        Some(EXE_113B) | Some(EXE_113) => {}
        Some(_) => return Version::Unknown(format!("{}: this JA.EXE is not Jagged Alliance 1.13 or 1.13b.\n\nThe port reads \
            its tables from JA.EXE and needs the GOG version (1.13) or the official 1.13b patch.", exe.display())),
        // Insert #14731 part 5: say where the game files go (the words of main.rs find_game).
        None => return Version::Unknown(format!("{}: cannot read JA.EXE.\n\nCopy your GOG Jagged Alliance folder (the one \
            with JA1.gog and JA.EXE) into the \"game\" folder beside this program, then start it again.", exe.display())),
    }
    let dir = exe.parent().unwrap_or(Path::new("."));
    let dat = |n: &str| crate::iso::find_any_case(dir, &format!("DAT/{}", n)).and_then(|p| sha(&p));
    if e.as_deref() == Some(EXE_113B) && dat("XRA.DAT").as_deref() == Some(XRA_113B)
        && dat("QUESTS.DAT").as_deref() == Some(QUESTS_113B)
    {
        Version::B113b
    } else {
        Version::Gog113
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_and_missing_exe() {
        let d = std::env::temp_dir().join(format!("ja1_version_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("JA.EXE");
        assert!(matches!(check(&exe), Version::Unknown(t) if t.contains("cannot read")));
        std::fs::write(&exe, b"MZ not the game").unwrap();
        assert!(matches!(check(&exe), Version::Unknown(t) if t.contains("not Jagged Alliance")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn patch_files_decide_113b() {
        // The four mixes of JA.EXE and DAT/ from build/game113b (1.13b) and rom (GOG 1.13); skips without the files.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (b, g) = (root.join("build/game113b"), root.join("rom"));
        if !b.join("JA.EXE").is_file() || !g.join("JA.EXE").is_file() {
            return;
        }
        let d = std::env::temp_dir().join(format!("ja1_version_mix_{}", std::process::id()));
        let mut got = vec![];
        for (exe, dat) in [(&b, &b), (&g, &g), (&b, &g), (&g, &b)] {
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("DAT")).unwrap();
            std::fs::copy(exe.join("JA.EXE"), d.join("JA.EXE")).unwrap();
            for f in ["XRA.DAT", "QUESTS.DAT"] {
                std::fs::copy(dat.join("DAT").join(f), d.join("DAT").join(f)).unwrap();
            }
            got.push(check(&d.join("JA.EXE")));
        }
        // 1.13b exe + 1.13b XRA + 1.13 QUESTS: still 1.13 (each file counts)
        std::fs::copy(b.join("JA.EXE"), d.join("JA.EXE")).unwrap();
        std::fs::copy(b.join("DAT/XRA.DAT"), d.join("DAT/XRA.DAT")).unwrap();
        std::fs::copy(g.join("DAT/QUESTS.DAT"), d.join("DAT/QUESTS.DAT")).unwrap();
        got.push(check(&d.join("JA.EXE")));
        // 1.13b exe + 1.13 XRA + 1.13b QUESTS: 1.13
        std::fs::copy(g.join("DAT/XRA.DAT"), d.join("DAT/XRA.DAT")).unwrap();
        std::fs::copy(b.join("DAT/QUESTS.DAT"), d.join("DAT/QUESTS.DAT")).unwrap();
        got.push(check(&d.join("JA.EXE")));
        let _ = std::fs::remove_dir_all(&d);
        use Version::*;
        assert_eq!(got, [B113b, Gog113, Gog113, Gog113, Gog113, Gog113]);
    }

    #[test]
    fn any_case_finds_lowercase_parts() {
        // iso::any_case (Insert #14698 B4): a lowercase extract is found under the uppercase names; a new name stays.
        let d = std::env::temp_dir().join(format!("ja1_anycase_{}", std::process::id()));
        std::fs::create_dir_all(d.join("dat")).unwrap();
        std::fs::write(d.join("dat").join("main.dat"), b"m").unwrap();
        assert_eq!(crate::iso::any_case(&d.join("DAT").join("MAIN.DAT")), d.join("dat").join("main.dat"));
        assert_eq!(crate::datacache::read(d.join("DAT").join("MAIN.DAT")).unwrap(), b"m");
        assert_eq!(crate::iso::any_case(&d.join("DAT").join("NEW.SAV")), d.join("DAT").join("NEW.SAV"));
        // a relative path stays relative (cargo test runs in the crate folder)
        assert_eq!(crate::iso::any_case(std::path::Path::new("SRC/VERSION.RS")), std::path::Path::new("src/version.rs"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
