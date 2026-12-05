//! Insert #14729 part 1: a plain GOG 1.13 folder reads the 1.13b data, with no patch download.
//!
//! JA.EXE 1.13b changes only its version text and padding (#24); the play difference is data the port reads through
//! `iso::game_file`: DAT\QUESTS.DAT (204 bytes: record 5 = the 5 real quest H antidote boxes, record 6 = two quest G
//! clue tiles) and DAT\XRA.DAT (4 bytes: sector 23 items 6 + 7 and sector 22 item 22 blast kinds, sector 1 template
//! 12 item 8). `apply` puts the 1.13b bytes into a file whose SHA-256 is the 1.13 one; any other content (the 1.13b
//! patch files, 1.15m, an edit) stays unchanged. The table comes from tools/fix113b_table.py (`--check` in ./t check).

/// The 1.13b bytes when `name` is DAT\XRA.DAT or DAT\QUESTS.DAT (any case, either slash) with the 1.13 content; else
/// `data` unchanged.
pub fn apply(name: &str, data: Vec<u8>) -> Vec<u8> {
    let n = name.replace('/', "\\").to_ascii_uppercase();
    let (hash, table): (&str, &[(u32, u8, u8)]) = if n == "DAT\\XRA.DAT" || n.ends_with("\\DAT\\XRA.DAT") {
        (XRA_113, &XRA)
    } else if n == "DAT\\QUESTS.DAT" || n.ends_with("\\DAT\\QUESTS.DAT") {
        (QUESTS_113, &QUESTS)
    } else {
        return data;
    };
    if hex(&crate::record::sha256(&data)) != hash {
        return data;
    }
    let mut data = data;
    for &(at, old, new) in table {
        debug_assert_eq!(data[at as usize], old);
        data[at as usize] = new;
    }
    data
}

/// True when `data` (DAT\XRA.DAT or DAT\QUESTS.DAT, by `name`) is the 1.13 content that `apply` changes.
pub fn is_113(name: &str, data: &[u8]) -> bool {
    let h = hex(&crate::record::sha256(data));
    let n = name.to_ascii_uppercase();
    (n.ends_with("XRA.DAT") && h == XRA_113) || (n.ends_with("QUESTS.DAT") && h == QUESTS_113)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

// BEGIN fix113b_table (generated)
/// DAT\XRA.DAT: SHA-256 of the 1.13 bytes (703752 B) and of the 1.13b bytes.
pub const XRA_113: &str = "91b775c9b97eef4689179f71bbd89318563d01b28a4b9f832945dbfec5994d5a";
pub const XRA_113B: &str = "a32d6cf7f3bc6f568ff82cc118f3d3c88cf966f3afb31d0b3b12cc15c20ae87e";
/// DAT\XRA.DAT: (offset, 1.13 byte, 1.13b byte).
pub const XRA: [(u32, u8, u8); 4] = [
    (18170, 249, 252), (274009, 20, 99), (285745, 99, 2), (285757, 99, 2),
];
/// DAT\QUESTS.DAT: SHA-256 of the 1.13 bytes (750 B) and of the 1.13b bytes.
pub const QUESTS_113: &str = "7ce9b113dff44a37d521b7a020dfb8b17c7da5124ff81855c7e5e445e634648c";
pub const QUESTS_113B: &str = "39b35f8c9d4523a5bc53c6a0701bef762059ad8de34a8c7fdf9fd5b0261d875b";
/// DAT\QUESTS.DAT: (offset, 1.13 byte, 1.13b byte).
pub const QUESTS: [(u32, u8, u8); 204] = [
    (0, 23, 54), (2, 232, 0), (3, 3, 0), (4, 232, 0), (5, 3, 0), (6, 24, 6),
    (8, 232, 145), (9, 3, 5), (10, 23, 24), (12, 232, 0), (13, 3, 0), (14, 232, 0),
    (15, 3, 0), (16, 13, 41), (18, 232, 7), (20, 23, 18), (22, 232, 0), (23, 3, 0),
    (24, 232, 0), (25, 3, 0), (26, 33, 55), (28, 232, 124), (29, 3, 1), (30, 23, 41),
    (32, 232, 0), (33, 3, 0), (34, 232, 0), (35, 3, 0), (36, 34, 4), (38, 232, 177),
    (39, 3, 6), (40, 23, 39), (42, 232, 0), (43, 3, 0), (44, 232, 0), (45, 3, 0),
    (46, 14, 51), (48, 232, 55), (49, 3, 6), (50, 32, 54), (52, 232, 0), (53, 3, 0),
    (54, 232, 0), (55, 3, 0), (56, 33, 4), (58, 232, 177), (59, 3, 6), (60, 32, 24),
    (62, 232, 0), (63, 3, 0), (64, 232, 0), (65, 3, 0), (66, 42, 51), (68, 232, 55),
    (69, 3, 6), (70, 32, 18), (72, 232, 0), (73, 3, 0), (74, 232, 0), (75, 3, 0),
    (76, 43, 41), (78, 232, 7), (80, 32, 41), (82, 232, 0), (83, 3, 0), (84, 232, 0),
    (85, 3, 0), (86, 34, 6), (88, 232, 145), (89, 3, 5), (90, 32, 39), (92, 232, 0),
    (93, 3, 0), (94, 232, 0), (95, 3, 0), (96, 44, 55), (98, 232, 124), (99, 3, 1),
    (100, 52, 54), (102, 232, 0), (103, 3, 0), (104, 232, 0), (105, 3, 0), (106, 53, 41),
    (108, 232, 7), (110, 52, 24), (112, 232, 0), (113, 3, 0), (114, 232, 0), (115, 3, 0),
    (116, 51, 4), (118, 232, 177), (119, 3, 6), (120, 52, 18), (122, 232, 0), (123, 3, 0),
    (124, 232, 0), (125, 3, 0), (126, 43, 51), (128, 232, 55), (129, 3, 6), (130, 52, 41),
    (132, 232, 0), (133, 3, 0), (134, 232, 0), (135, 3, 0), (136, 50, 55), (138, 232, 124),
    (139, 3, 1), (140, 52, 39), (142, 232, 0), (143, 3, 0), (144, 232, 0), (145, 3, 0),
    (146, 44, 6), (148, 232, 145), (149, 3, 5), (150, 6, 54), (152, 232, 0), (153, 3, 0),
    (154, 232, 0), (155, 3, 0), (156, 5, 55), (158, 232, 124), (159, 3, 1), (160, 6, 24),
    (162, 232, 0), (163, 3, 0), (164, 232, 0), (165, 3, 0), (166, 16, 6), (168, 232, 145),
    (169, 3, 5), (170, 6, 18), (172, 232, 0), (173, 3, 0), (174, 232, 0), (175, 3, 0),
    (176, 15, 4), (178, 232, 177), (179, 3, 6), (180, 6, 41), (182, 232, 0), (183, 3, 0),
    (184, 232, 0), (185, 3, 0), (186, 25, 51), (188, 232, 55), (189, 3, 6), (190, 6, 39),
    (192, 232, 0), (193, 3, 0), (194, 232, 0), (195, 3, 0), (196, 14, 41), (198, 232, 7),
    (202, 232, 0), (203, 3, 0), (204, 232, 0), (205, 3, 0), (206, 44, 51), (208, 232, 55),
    (209, 3, 6), (210, 54, 24), (212, 232, 0), (213, 3, 0), (214, 232, 0), (215, 3, 0),
    (216, 45, 55), (218, 232, 124), (219, 3, 1), (220, 54, 18), (222, 232, 0), (223, 3, 0),
    (224, 232, 0), (225, 3, 0), (226, 43, 6), (228, 232, 145), (229, 3, 5), (230, 54, 41),
    (232, 232, 0), (233, 3, 0), (234, 232, 0), (235, 3, 0), (236, 53, 41), (238, 232, 7),
    (240, 54, 39), (242, 232, 0), (243, 3, 0), (244, 232, 0), (245, 3, 0), (246, 55, 4),
    (248, 232, 177), (249, 3, 6), (252, 200, 199), (262, 200, 199), (272, 200, 199), (282, 200, 199),
    (292, 200, 199), (402, 126, 70), (412, 126, 70), (422, 126, 70), (432, 126, 70), (442, 126, 70),
];
// END fix113b_table
