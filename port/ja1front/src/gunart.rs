//! Gun pictures of the mods (#123 c16292, approved c16293; Insert #16297 part 9): the guns of `more_guns` as own pictures
//! of the inventory bank, and the 14 retail guns drawn again (option `gun_art`). Only our own drawing is in this file. A
//! picture that starts from a game picture (the handguns, the Python) is a `Recipe`: it is built at load
//! from the player's own files.
use crate::invdraw::InvData;
use crate::sprite::Px;
use ja1logic::guns::{GUNS, UZI_TYPE};

/// Width of a gun picture; every item picture has 16 rows.
pub(crate) const WIDE: usize = 42;
const CLEAR: u8 = 0;
/// The colour that darkens what is under it.
const SHADOW: u8 = 0x17;
const SNAKE_ID: u8 = 3;
const UZI_ID: u8 = 5;
/// The item whose retail picture (a revolver with a long barrel) the Python has without the Deadly Games picture.
const LONG_REVOLVER: usize = 7;

/// A picture made from another one: column x (`from..to`, shift) and row y take source pixel (x + shift, y + dy), its
/// colour goes through `map` (a colour that is not in it stays), then the rows `own` go on top. `left` moves the result.
struct Recipe {
    left: usize,
    wide: usize,
    cols: &'static [(usize, usize, isize)],
    dy: usize,
    map: &'static [(u8, u8)],
    own: &'static [&'static str],
}

/// The characters of the rows below and their palette colours; a space = no pixel. Only colours that keep their look on
/// every screen (test `colours_hold_on_every_screen`): 0xB8 is a dark grey in tileset 0, but light blue on the map screens.
const KEY: &str = "K0123456789ABCDEFHIJLMNOPQRSTUVWXYZab";
const COLOURS: [u8; 37] = [226, 225, 1, 230, 107, 227, 111, 9, 182, 12, 82, 80, 47, 81, 50, 51, 231, 242, 243, 48, 190, 191, 10, 2, 253, 79, 189, 3, 232, 223, 228, 185, 224, 246, 245, 251, 240];

/// Pictures drawn by us: gun id (guns::GUNS), place of the first column in the 42 pixels, rows.
#[rustfmt::skip]
const OWN: [(u8, usize, &[&str]); 8] = [
    // FN FAL
    (12, 0, &[
        "",
        "         K",
        "         K5        0KKK0   0",
        "         0433343233233332334",
        "K3K343434346N6A6N63444K4K44K0N6N66N66N6N",
        "51515151515MANMAMN0KK0K0KK0056N6NN6N6N66M",
        "           1EOEOE150050050055MNAMNAN6N6NM",
        "                 0KK0  0 4 N6M1 OMNAMNANNM",
        "                 5005  505516NM1  EOMANMM1",
        "                 10KK0      1N6M1   EOOMM1",
        "                 15005       1N6M1     111",
        "                  0KK0        1MM1",
        "                  1111         111",
    ]),
    // Sharps
    (1, 0, &[
        "",
        "",
        "                            01",
        " K                         01",
        "V434VV4V34VV4V434VV4VV432V301",
        "0XK0X00XK0X00X0K0X00X00V434KXR6R",
        "11111111111R6R66R6R66R6KV0V4K6R6R6R6R",
        "           EMDMMDMDMMDM0X0X0XR6RMR6R6R6R64",
        "                       K1 4 1MMR6RMR6R6R6K",
        "                        K V  K   EMR6RMR6K",
        "                         K44K       EMRMRX",
        "                                       111",
    ]),
    // Winchester 66
    (2, 0, &[
        "",
        "",
        "                           0X",
        " K               K4       0X1",
        "V43V444V444V434V444KbbbbbHbH",
        "11K11111111M64M6MM6MHbHH11HHIW6",
        "4KV4KKK4KKKSMKSMSSMSHHHIHHHIJM6WW6WW",
        " 1111111111111111111IIIJJIIJJSM6M6M66WW6WH",
        "                       0 K 0X  ESM6M6M6MMb",
        "                       0   X00X   ESMM6MMH",
        "                        0K0X   0    ESSMMI",
        "                            X00X       EE1",
    ]),
    // Thompson
    (4, 0, &[
        "",
        "",
        "0                 4       K4KK",
        "K4KKKKKV0V0V0V04V4V44VVV4V4V4K",
        "X1X11110101010XK001X000K00X001",
        "       66M6M6M1X0X10XX0X0XXSM66",
        "        6M6SSS10401 4 M6MS EM6MWW6WW6W",
        "         M6MS  XKX10KK06M6S  ESM6M6M6MW6WW",
        "         6M6S  0401     M6MS   ESMM6M6M6M6",
        "          M6MS XKX1     6M6S     ESMM6M6M6",
        "          1SS1 0401      M6MW      ESMM6MS",
        "               XKX1      1SS1        ESSMS",
        "               0401                    E11",
        "               1111",
    ]),
    // MP5
    (6, 0, &[
        "   K4K                K4",
        "   K 0               04K0",
        "   0K04K4K4K44V4VV3VV3V444K0        0K0",
        " 3V31P0P0P0P0PK4K01X10K0K00X4K4K4K4K44K1",
        " 1111XPXPXPXPX10K000X00X0X11111111111K01",
        "      11PXPXP1KV40PXPPXPX1           K01",
        "          111 XK0X1XPXPP1            0X1",
        "              PKX1 0 4 XPX1           0X1",
        "              XKP1 0KK0P0PX1          11",
        "             PKX1       XP0P1",
        "             XKP1        P0PX1",
        "            PKX1         1PXP1",
        "            XKP1          1111",
        "           PKX1",
        "           111",
    ]),
    // Sawed-off
    (7, 0, &[
        "",
        "",
        "        4",
        "       3V4VV4V4V4VKV4V44K",
        "       X46WM6WM6W104K40K0W6",
        "        KR6MR6MR6KXK0K00X66W6",
        "        XMMSMMSMM11XX0XX1M6M6W",
        "         11111111   0 4 0  SM66W",
        "                     0K0     SM66",
        "                              M6M6",
        "                              SM6M",
        "                               SSM",
        "                               111",
    ]),
    // Remington 700
    (8, 0, &[
        "",
        "",
        "",
        "",
        " 4                    4222222",
        "F2F2F2F2222222222222223FFFFF3434",
        "51515151515168666866686668666T66 866866861",
        "             N6NN6NN6NN6NN6NNFT6N6N6NN6NN5",
        "               MMOMMOMM5555MNNN6NN6N6NN6N5",
        "                        0 4 0MNNM MNN6NNN5",
        "                         0K0  MME   MMNNN5",
        "                                      MMM1",
    ]),
    // Steyr AUG
    (9, 2, &[
        "",
        "            32222222223",
        "            50000000051",
        "             K4K   K4K",
        "         K443333333333",
        "4323232324334YYYYYYYYYYYYYYYYYYYYYYYYZ",
        "5151515155005ZZZZZZZZZZZa4444KaZZZZZZa",
        "         YZa aZZZaaZZZZZZaZZZZZZZZZZZa",
        "         YZa   a  K ZYZaa0KK0aZZZZZZZa",
        "         YZa   a    YZa  4K40 aZZZZZZa",
        "          aU    a   ZYZU  0KK0  UaaaaU",
        "                 aaaaZaU  4K40",
        "                           0KK5",
        "                            111",
    ]),
];

/// The long retail guns drawn again by us (items 8..=14).
#[rustfmt::skip]
const REDRAWN: [(u8, &[&str]); 7] = [
    // Ithaca 37
    (8, &[
        "",
        "",
        "",
        " 4",
        "V4VV4V4VV4V4VV4V4VV4VKV4V44K",
        "11111111111116WM6WM6W04K40K0WW6",
        "    34K4K4K4KR6MR6MR6XK0K00X6M66W66WW6WW6X",
        "    X11111111MMSMMSMM1XX0XX1M6MM6MM66M66M0",
        "             11111111  0 4 0 SMS6MM6MM6M6X",
        "                        0K0    SSSSSMM6MMX",
        "                                SS   SMSM1",
        "                                       SS1",
    ]),
    // Mossberg 590
    (9, &[
        "",
        "",
        "",
        " 4",
        "4V444V444K444K444K44K444KKKK0",
        "11111111110U0U0U0U0U00000000X000X",
        " V4V4V4V4VKXKXKXKXKX00111100XPXPX00X0000X",
        " X1X1X1X1XX1X1X1X1X11XXXXX1XX1PXPXPXPXPXP1",
        "                       0 4 0   1PXPXPXPXP1",
        "                        X0X       1PXPXPX1",
        "                                    1PXPP1",
        "                                       111",
    ]),
    // M14
    (10, &[
        "",
        "",
        "                     5K 0",
        " 50   0          0KK0KKK0055",
        " 03234334326N6A6N6443323434KK5",
        " 101501055MNMAMNM50KK0K4K005116N66N66",
        "  11 111ANMANMNMA515005150MMNM6N6N6N6N6M",
        "         EOMOMOMO10111OMOAMNANMANM6NM6NM1",
        "                  50051 1 1EMAMNMANMNM6M1",
        "                 10K051  51  EOMAMMNAMNM1",
        "                 150051       EEOOMAMNMM1",
        "                 10K05              OOMM1",
        "                 15005                111",
        "                 11111",
    ]),
    // M16
    (11, &[
        "",
        "          0           K4344K",
        "          0K         01   100",
        "          50 K4K4K4K4K1  5150K       00KK",
        "K323433434340K0K0K0KK443344KK00 500KKKKP0",
        "15150151505P5P5P5P5P50K00K000550K0P0P0P0P",
        "          11P1P1P1P1P5PP0KP0P5P5P5P5P5P5P5",
        "                   15115P0P5111   1P5P5PP",
        "                  10P51 1 15P01      P5PP",
        "                  5P0P1  111P5P1       P1",
        "                 10P51      10P51",
        "                 5P0P1       1P51",
        "                15P51         11",
        "                 111",
    ]),
    // Modified Mossberg
    (12, &[
        "",
        "",
        "",
        "3F3F3F3F3F3F3F",
        "V3V3V3V3V3V3V3444K44K444KKKK0",
        "11111111110U0U0U0U0U00000000X000X",
        " V4V4V4V4VKXKXKXKXKX00111100XPXPX00X0000X",
        " X1X1X1X1XX1X1X1X1X11XXXXX1XX1PXPXPXPXPXP1",
        "                       0 4 0   1PXPXPXPXP1",
        "                        X0X       1PXPXPX1",
        "                                    1PXPP1",
        "                                       111",
    ]),
    // Modified M14
    (13, &[
        "",
        "         3   4",
        "      2T2T2T2T2T2     5K 0",
        "  50  K1K1K1K1K1K 0KK0KKK0055",
        "  032332323232323N6443323434KK5",
        "  101501055MNMAMNM50KK0K4K005116N66N66",
        "   11 111ANMANMNMA515005150MMNM6N6N6N6N6M",
        "          EOMOMOMO10111OMOAMNANMANM6NM6NM1",
        "                   50051 1 1EMAMNMANMNM6M1",
        "                  10K051  51  EOMAMMNAMNM1",
        "                  150051       EEOOMAMNMM1",
        "                  10K05              OOMM1",
        "                  15005                111",
        "                  11111",
    ]),
    // Modified M16
    (14, &[
        "",
        "          0           K4344K",
        "          02T2T2T2T2T01   100",
        "          5K1K1K1K1K1K1  5150K       00KK",
        "K32343343433232323232443344KK00 500KKKKP0",
        "15150151505P5P5P5P5P50K00K000550K0P0P0P0P",
        "          11P1P1P1P1P5PP0KP0P5P5P5P5P5P5P5",
        "                   15115P0P5111   1P5P5PP",
        "                  10P51 1 15P01      P5PP",
        "                  5P0P1  111P5P1       P1",
        "                 10P51      10P51",
        "                 5P0P1       1P51",
        "                15P51         11",
        "                 111",
    ]),
];

/// The retail handguns (items 1..=7), each made from its own picture.
#[rustfmt::skip]
const HANDGUNS: [Recipe; 7] = [
    // .38
    Recipe { left: 0, wide: 30, cols: &[(0, 30, 0)], dy: 0, map: &[(39, 9), (78, 191), (79, 191), (80, 191), (81, 9), (82, 50), (83, 50), (84, 50), (106, 230), (107, 228), (109, 226)],
        own: &[
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "                      M6",
            "",
            "",
            "",
            "                     6",
        ] },
    // Colt .45
    Recipe { left: 0, wide: 30, cols: &[(0, 30, 0)], dy: 0, map: &[(48, 111), (80, 191), (81, 10), (104, 232), (107, 230), (109, 226), (223, 1), (224, 111), (228, 107), (229, 230), (230, 231), (231, 232), (234, 232), (235, 232)],
        own: &[
            "",
            "",
            "",
            "",
            "",
            "",
            "                  6NNM 6",
            "",
            "",
            "                    6M",
            "                     6N",
            "                      M",
            "                    6 6N",
            "                       6",
            "                     6 NN",
        ] },
    // Beretta
    Recipe { left: 0, wide: 30, cols: &[(0, 30, 0)], dy: 0, map: &[(223, 1), (224, 111), (227, 107), (228, 230), (229, 231), (230, 232), (231, 232)],
        own: &[
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "                   1 1",
            "                    1 1K",
            "                     1 1",
            "                    1 1 1",
            "                     1 1 1",
            "                      1   1",
            "                       1K1K",
        ] },
    // .357 Magnum
    Recipe { left: 0, wide: 30, cols: &[(0, 30, 0)], dy: 0, map: &[(106, 230), (107, 228), (108, 227), (109, 226), (224, 223), (226, 225), (229, 228), (230, 107), (250, 9), (252, 223)],
        own: &[
            "",
            "",
            "",
            "",
            "                K",
            "",
            "",
            "                     0",
            "                     0U",
            "                     U0U0",
            "                     0  U",
            "               0    U  U",
            "                       0",
        ] },
    // Modified .45
    Recipe { left: 0, wide: 42, cols: &[(0, 42, 0)], dy: 0, map: &[(48, 111), (80, 10), (81, 10), (104, 232), (107, 230), (109, 226), (223, 1), (224, 111), (228, 107), (229, 230), (230, 231), (231, 232), (233, 232)],
        own: &[
            "",
            "",
            "",
            "",
            "",
            "",
            "                              6N6M N",
            "",
            "                               6",
            "                                6M",
            "                                M",
            "                                 6M",
            "                                 M6",
            "                                   M",
            "                                 6M6",
        ] },
    // Modified 9mm
    Recipe { left: 0, wide: 42, cols: &[(0, 42, 0)], dy: 0, map: &[(223, 1), (224, 111), (228, 107), (229, 230), (230, 231), (231, 232)],
        own: &[
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "                               1 1",
            "                                1 1K",
            "                                 1 1",
            "                                1 1 1",
            "                                 1 1 1",
            "                                  1   1",
            "                                   1K1K",
        ] },
    // Modified .357
    Recipe { left: 0, wide: 42, cols: &[(0, 42, 0)], dy: 0, map: &[(106, 230), (107, 228), (108, 227), (109, 226), (224, 223), (226, 225), (229, 228), (230, 107), (250, 9), (252, 223)],
        own: &[
            "",
            "",
            "",
            "",
            "                              K",
            "",
            "",
            "                                   0",
            "                                   0U",
            "                                   U0U0",
            "                                   0  U",
            "                             0    U  U",
            "                                     0",
        ] },
];

/// The Python, made from picture 23 of the Deadly Games INV.DAT (its item 9): frame and grip; the barrel is ours.
#[rustfmt::skip]
const SNAKE: Recipe = Recipe { left: 3, wide: 42, cols: &[(11, 42, 4)], dy: 0, map: &[(10, 190), (11, 190), (12, 10), (47, 191), (48, 2), (49, 51), (50, 51), (108, 228), (109, 226), (111, 253), (185, 10), (190, 2), (191, 2), (223, 1), (224, 111), (228, 107), (245, 185), (246, 182)],
        own: &[
            "  04",
            " 4244324333 3",
            " 50105150051",
            " K40KK0KK4K0K",
            " P5P1P5PP5P1P",
            " 1K5K105001K0",
            "  11111111111",
            "",
            "",
            "                             L",
        ] };

/// The Modified Python: the same frame and grip with a longer barrel of our own, with slots.
#[rustfmt::skip]
const SNAKE_MOD: Recipe = Recipe { left: 0, wide: 42, cols: &[(28, 42, -3)], dy: 0, map: &[(10, 190), (11, 190), (12, 10), (47, 191), (48, 2), (49, 51), (50, 51), (109, 226), (110, 225), (111, 253), (185, 10), (190, 2), (191, 2), (223, 1), (224, 111), (228, 107), (245, 190), (246, 182)],
        own: &[
            "  04",
            " 42433F4F334324333434V33344W",
            " 5015005150051500515500P0344",
            " K40KK04KK0KK0KK4K0KPP5K401P",
            " P5PP1P5PPP1P5PP5P1P5P15KVV4",
            " 1K50010050K105001K051P5001P",
            "  111111111111111111 11P000K",
            "                      11P555",
            "                           1",
            "                           1",
        ] };

/// The pictures of the Modified guns (steel barrel with slots, SMGs and Steyr AUG with a steel piece at the muzzle), as `OWN`.
#[rustfmt::skip]
const MODIFIED: [(u8, usize, &[&str]); 8] = [
    // FN FAL
    (12, 0, &[
        "",
        "         K",
        "         K5        0KKK0   0",
        "2T2T2T2T20433343233233332334",
        "K1K1K1K1K346N6A6N63444K4K44K0N6N66N66N6N",
        "32323232315MANMAMN0KK0K0KK0056N6NN6N6N66M",
        "           1EOEOE150050050055MNAMNAN6N6NM",
        "                 0KK0  0 4 N6M1 OMNAMNANNM",
        "                 5005  505516NM1  EOMANMM1",
        "                 10KK0      1N6M1   EOOMM1",
        "                 15005       1N6M1     111",
        "                  0KK0        1MM1",
        "                  1111         111",
    ]),
    // Sharps
    (1, 0, &[
        "",
        "",
        "                            01",
        "3F3F3F3F3F3F3F             01",
        "K1K1K1K1K1K1K1434VV4VV432V301",
        "V3V3V3V3V3V3V30K0X00X00V434KXR6R",
        "11111111111R6R66R6R66R6KV0V4K6R6R6R6R",
        "           EMDMMDMDMMDM0X0X0XR6RMR6R6R6R64",
        "                       K1 4 1MMR6RMR6R6R6K",
        "                        K V  K   EMR6RMR6K",
        "                         K44K       EMRMRX",
        "                                       111",
    ]),
    // Winchester 66
    (2, 0, &[
        "",
        "",
        "                           0X",
        "3F3F3F3F3F3F3    K4       0X1",
        "V3V3V3V3V3V3V34V444KbbbbbHbH",
        "11K11111111M64M6MM6MHbHH11HHIW6",
        "4KV4KKK4KKKSMKSMSSMSHHHIHHHIJM6WW6WW",
        " 1111111111111111111IIIJJIIJJSM6M6M66WW6WH",
        "                       0 K 0X  ESM6M6M6MMb",
        "                       0   X00X   ESMM6MMH",
        "                        0K0X   0    ESSMMI",
        "                            X00X       EE1",
    ]),
    // Thompson
    (4, 0, &[
        "",
        "",
        "3F3F3F            4       K4KK",
        "K1K1K1KV0V0V0V04V4V44VVV4V4V4K",
        "V3V3V310101010XK001X000K00X001",
        "       66M6M6M1X0X10XX0X0XXSM66",
        "        6M6SSS10401 4 M6MS EM6MWW6WW6W",
        "         M6MS  XKX10KK06M6S  ESM6M6M6MW6WW",
        "         6M6S  0401     M6MS   ESMM6M6M6M6",
        "          M6MS XKX1     6M6S     ESMM6M6M6",
        "          1SS1 0401      M6MW      ESMM6MS",
        "               XKX1      1SS1        ESSMS",
        "               0401                    E11",
        "               1111",
    ]),
    // MP5
    (6, 0, &[
        "     K4K                K4",
        "     K 0               04K0",
        "3F3F30K04K4K4K44V4VV3VV3V444K0        0K0",
        "K1K1K31P0P0P0P0PK4K01X10K0K00X4K4K4K4K44K1",
        "V3V3V11XPXPXPXPX10K000X00X0X11111111111K01",
        "        11PXPXP1KV40PXPPXPX1           K01",
        "            111 XK0X1XPXPP1            0X1",
        "                PKX1 0 4 XPX1           0X",
        "                XKP1 0KK0P0PX1          11",
        "               PKX1       XP0P1",
        "               XKP1        P0PX1",
        "              PKX1         1PXP1",
        "              XKP1          1111",
        "             PKX1",
        "             111",
    ]),
    // Remington 700
    (8, 0, &[
        "",
        "",
        "",
        "",
        "2T2T2T2T2T2           4222222",
        "K1K1K1K1K1K222222222223FFFFF3434",
        "32323232323168666866686668666T66 866866861",
        "             N6NN6NN6NN6NN6NNFT6N6N6NN6NN5",
        "               MMOMMOMM5555MNNN6NN6N6NN6N5",
        "                        0 4 0MNNM MNN6NNN5",
        "                         0K0  MME   MMNNN5",
        "                                      MMM1",
    ]),
    // Steyr AUG
    (9, 2, &[
        "",
        "            32222222223",
        "            50000000051",
        "             K4K   K4K",
        "2T2T2T2T2K443333333333",
        "K1K1K1K1K4334YYYYYYYYYYYYYYYYYYYYYYYYZ",
        "3232323235005ZZZZZZZZZZZa4444KaZZZZZZa",
        "         YZa aZZZaaZZZZZZaZZZZZZZZZZZa",
        "         YZa   a  K ZYZaa0KK0aZZZZZZZa",
        "         YZa   a    YZa  4K40 aZZZZZZa",
        "          aU    a   ZYZU  0KK0  UaaaaU",
        "                 aaaaZaU  4K40",
        "                           0KK5",
        "                            111",
    ]),
    // Ithaca 37
    (10, 0, &[
        "",
        "",
        "",
        "3F3F3F3F3F3F3",
        "V3V3V3V3V3V3VV4V4VV4VKV4V44K",
        "11111111111116WM6WM6W04K40K0WW6",
        "    34K4K4K4KR6MR6MR6XK0K00X6M66W66WW6WW6X",
        "    X11111111MMSMMSMM1XX0XX1M6MM6MM66M66M0",
        "             11111111  0 4 0 SMS6MM6MM6M6X",
        "                        0K0    SSSSSMM6MMX",
        "                                SS   SMSM1",
        "                                       SS1",
    ]),
];

/// The gun kit (#123 c16241, gunkit.png; Insert #16340 part 3): 16 rows of 30 colours in hex, shadow included.
const GUN_KIT: [&str; 16] = [
    "000000000000f5f56b6a6bf5f5f5f5f5f5f56b6a6bf5f5f5f50000000000",
    "000000000000f53131693131313131313131316931313131f50000000000",
    "000000000000f53130303030303030303030303030303031f50000000000",
    "000000000000f53130303069e6e6e6e6e3e3fd3030303031f50000000000",
    "000000000000f531303030fee3e3fde6e3fdfd4c30303031f50000000000",
    "000000000000f53130303030fefefefdfd304c4930303031f50000000000",
    "000000000000f531303030303030303030304c4930303031f50000000000",
    "000000000000f5dfdfdfdfdfdfdfdfdfdfdf30dfdfdfdf31f50000000000",
    "000000000000f3f0f3f0f3f0f3f0e669696969e64c49dffbf50000000000",
    "0000000000313131dfdfdfdfdfdfdfdfdfdfdfdfdfdffbfb171717171717",
    "00000000f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6fbfbfb171717171700",
    "00000000f6f6ebebf6f6f6f6f6f6f6f6f6ebebf6f6fbfbfb171717170000",
    "00000000f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6fbfbfb171717000000",
    "00000000f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6fbfb17171700000000",
    "00000000f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6fb1717170000000000",
    "000000000017171717171717171717171717171717171700000000000000",
];

/// Appends the picture of the gun kit as bank picture `guns::KIT_ROW`, in the middle of the 42 pixels. Call it after
/// `add_pictures` and the item row of the kit.
pub(crate) fn add_kit_picture(d: &mut InvData) {
    let t = ja1logic::guns::KIT_ROW as usize;
    if d.inv_off.len() != t || d.item_types.len() != 12 * (t + 1) {
        return;
    }
    d.item_types[12 * t + 4] = t as u8;
    d.inv_off.push(d.inv.len());
    for r in GUN_KIT {
        let mut row = [CLEAR; WIDE];
        for (i, px) in row[6..36].iter_mut().enumerate() {
            *px = u8::from_str_radix(&r[2 * i..2 * i + 2], 16).unwrap_or(CLEAR);
        }
        d.inv.extend_from_slice(&row);
    }
}

/// Puts `rows` on `out` from column `left`.
fn lay(out: &mut [u8], wide: usize, left: usize, rows: &[&str]) {
    for (y, r) in rows.iter().enumerate() {
        for (x, c) in r.bytes().enumerate().filter(|c| c.1 != b' ') {
            if let Some(k) = KEY.bytes().position(|q| q == c) {
                out[y * wide + left + x] = COLOURS[k];
            }
        }
    }
}

/// The shadow of every item picture: one pixel right and down of each pixel, where the picture is clear.
fn shade(px: &mut [u8], wide: usize) {
    for i in (wide + 1..px.len()).filter(|i| i % wide != 0) {
        if px[i] == CLEAR && !matches!(px[i - wide - 1], CLEAR | SHADOW) {
            px[i] = SHADOW;
        }
    }
}

fn drawn(wide: usize, left: usize, rows: &[&str]) -> Vec<u8> {
    let mut out = vec![CLEAR; 16 * wide];
    lay(&mut out, wide, left, rows);
    shade(&mut out, wide);
    out
}

/// The picture that `r` makes from `src` (`src_wide` x 16).
fn made(r: &Recipe, src: &[u8], src_wide: usize) -> Vec<u8> {
    let mut out = vec![CLEAR; 16 * r.wide];
    for &(from, to, shift) in r.cols {
        for x in from..to.min(r.wide - r.left) {
            let Some(at) = x.checked_add_signed(shift).filter(|&at| at < src_wide) else { continue };
            for y in 0..16 - r.dy {
                let c = src[(y + r.dy) * src_wide + at];
                if c != CLEAR && c != SHADOW {
                    out[y * r.wide + r.left + x] = r.map.iter().find(|m| m.0 == c).map_or(c, |m| m.1);
                }
            }
        }
    }
    lay(&mut out, r.wide, r.left, r.own);
    shade(&mut out, r.wide);
    out
}

/// Bank place and width of the picture of item `t`, when the bank holds it.
fn place(d: &InvData, t: usize) -> Option<(usize, usize)> {
    let pic = *d.item_types.get(12 * t + 4)?;
    let (at, wide) = (*d.inv_off.get(pic as usize)?, crate::invdraw::picture_size(pic).0);
    (at.checked_add(16 * wide)? <= d.inv.len()).then_some((at, wide))
}

/// Appends the pictures of `guns::rows` as bank pictures 139 + k and points the item rows 139 + k to them. `uzi` (plain,
/// Modified) and `snake` = the pictures of Deadly Games (DAT/DGGUNS.DAT). Without them the Uzi shows the picture of its base gun and
/// the Python the retail revolver with the long barrel.
pub(crate) fn add_pictures(d: &mut InvData, uzi: [Option<Vec<u8>>; 2], snake: Option<Vec<u8>>) {
    let first = UZI_TYPE as usize;
    if d.inv_off.len() != first || d.item_types.len() != 12 * (first + ja1logic::guns::rows().count()) {
        return;
    }
    let full = |p: &Vec<u8>| p.len() == 16 * WIDE;
    let [plain, steel] = uzi.map(|p| p.filter(full));
    for (k, g) in ja1logic::guns::rows().enumerate() {
        let modified = k >= GUNS.len();
        let px = match g.id {
            UZI_ID => steel.as_ref().filter(|_| modified).or(plain.as_ref()).cloned(),
            SNAKE_ID => snake.as_ref().filter(|p| full(p)).map(|p| made(if modified { &SNAKE_MOD } else { &SNAKE }, p, WIDE)),
            id if modified && MODIFIED.iter().any(|o| o.0 == id) => MODIFIED.iter().find(|o| o.0 == id).map(|o| drawn(WIDE, o.1, o.2)),
            id => OWN.iter().find(|o| o.0 == id).map(|o| drawn(WIDE, o.1, o.2)),
        };
        let row = 12 * (first + k) + 4;
        match px {
            Some(p) => {
                d.item_types[row] = (first + k) as u8;
                d.inv_off.push(d.inv.len());
                d.inv.extend_from_slice(&p);
            }
            None => {
                if g.id == SNAKE_ID {
                    d.item_types[row] = d.item_types[12 * LONG_REVOLVER + 4];
                }
                d.inv_off.push(usize::MAX / 2);
            }
        }
    }
}

/// Option `gun_art`: the pictures of items 1..=14 in the bank become the redrawn ones. Call it after `add_pictures`.
pub(crate) fn redraw_retail(d: &mut InvData) {
    for t in 1..=14usize {
        let Some((at, wide)) = place(d, t) else { continue };
        let px = match t {
            1..=7 => made(&HANDGUNS[t - 1], &d.inv[at..at + 16 * wide], wide),
            _ => REDRAWN.iter().find(|r| r.0 as usize == t).map_or_else(Vec::new, |r| drawn(WIDE, 0, r.1)),
        };
        if px.len() == 16 * wide {
            d.inv[at..at + px.len()].copy_from_slice(&px);
        }
    }
}

/// Rows of pixels: row, first column, colours.
type Rows = &'static [(i32, i32, &'static str)];
/// Ground sprites of our guns (Inserts #16345 part 5 and #16420 part 4, approved by the maintainer 2026-12-16): gun id, then rows of
/// pixels (row, first column, colours in hex, `..` = clear). All colours come from the retail gun sprites.
#[rustfmt::skip]
const GROUND: [(u8, Rows); 9] = [
    // FN FAL
    (12, &[(5, 7, "df e2 e1 df"), (6, 2, "e1 e0 e1 bf bf e1 e2 e1 bf bd bf"), (7, 7, "e0 .. 01 bf .. bf bf"), (8, 7, "01 .. .. 33")]),
    // Sharps
    (1, &[(5, 9, "df"), (6, 2, "e3 e2 e3 e2 e2 e3 e1 e4 bf be"), (7, 5, "bf 52 bf 52 df e1 df 52 bf be"), (8, 8, "df e0 .. .. .. 52")]),
    // Winchester 66
    (2, &[(5, 9, "df"), (6, 2, "e2 e1 e2 e1 bf bf 2e 2a bf bf"), (7, 3, "df df df bf 52 2f df bf be bf bf"), (8, 8, "e0 df .. .. 52 52")]),
    // Python
    (3, &[(6, 4, "e6 e4 e6 e4 e8 e6 df"), (7, 8, "e0 e2 df 33"), (8, 11, "33")]),
    // Thompson
    (4, &[(5, 7, "e0 .. e1"), (6, 2, "e1 df e1 e0 e2 e1 e2 e1 e2 bf be"), (7, 4, "bf bf .. e0 .. bf .. 52 bf be bf"), (8, 5, "52 .. e0 .. 52 .. .. 52 52")]),
    // MP5
    (6, &[(5, 3, "e1 .. .. .. .. .. e0"), (6, 2, "e2 df fd df e1 e2 e1 e0 e0 e0 e0 df"), (7, 4, "01 fd e0 df 01 .. fd .. .. df"), (8, 6, "df .. .. .. 01")]),
    // Sawed-off
    (7, &[(6, 5, "e2 e1 e2 e1 e0 bf"), (7, 5, "bf 52 bf e0 df 52 bf"), (8, 8, "df .. .. 52")]),
    // Remington 700
    (8, &[(5, 8, "e4"), (6, 2, "e3 e2 e3 e2 e3 e2 e4 e6 bf bd bf bd"), (7, 5, "bf bd bf bf e0 .. 52 bf bf")]),
    // Steyr AUG
    (9, &[(4, 6, "e2 e3 e1"), (5, 7, "e0 .. e0"), (6, 2, "e1 e1 e0 2f 2f 2f 2f 2f 2f 2f 2f"), (7, 5, "01 .. 01 df 01 df fa df"), (8, 10, "df")]),
];
/// Option `gun_art`: the ground sprites of the redrawn shotguns. Their places come after the rows of `GUNS`.
#[rustfmt::skip]
const GROUND_RETAIL: [Rows; 2] = [
    // Ithaca 37 (item 8, also Modified)
    &[(6, 2, "e2 e1 e2 e1 e1 bf be e1 e0 bf be bf"), (7, 4, "df 01 df bf 52 e0 df 52 bf be bf"), (8, 9, "df .. .. .. 52 52")],
    // Mossberg 590 (items 9 and 12)
    &[(6, 2, "e1 e0 e1 e0 df e0 e1 e0 fd fd"), (7, 3, "df e0 df 01 df 01 .. 01 fd fd fd"), (8, 12, "01 01")],
];

/// The place in `ground_sprites` of a retail gun that option `gun_art` redraws on the ground.
pub(crate) fn ground_place(item: u8) -> Option<usize> {
    match item {
        8 => Some(GUNS.len()),
        9 | 12 => Some(GUNS.len() + 1),
        _ => None,
    }
}

/// The ground sprite of each row of `GUNS`, then those of `GROUND_RETAIL`. `uzi` = UZI.SPR of Deadly Games; without it the
/// Uzi's sprite is empty (its place stays, so the other sprites keep their numbers).
pub(crate) fn ground_sprites(uzi: Option<Vec<Px>>) -> Vec<Vec<Px>> {
    let px = |rows: Rows| {
        rows.iter().flat_map(|&(row, col, s)| {
            s.split(' ').enumerate().filter_map(move |(i, c)| Some(Px { row, col: col + i as i32, val: u8::from_str_radix(c, 16).ok()? }))
        }).collect()
    };
    let own = GUNS.iter().map(|g| match g.id {
        UZI_ID => uzi.clone().unwrap_or_default(),
        id => GROUND.iter().find(|o| o.0 == id).map_or_else(Vec::new, |o| px(o.1)),
    });
    own.chain(GROUND_RETAIL.iter().map(|r| px(r))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fnv(px: &[u8]) -> u32 {
        px.iter().fold(0x811C_9DC5, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193))
    }

    fn files() -> Option<(&'static str, &'static str)> {
        let f = (concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/JA1.gog"), concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/JA.EXE"));
        std::path::Path::new(f.0).exists().then_some(f)
    }

    fn shown(d: &InvData, t: usize) -> Option<&[u8]> {
        let pic = d.item_types[12 * t + 4];
        let (at, w) = (d.inv_off[pic as usize], crate::invdraw::drawn_size(pic).0);
        d.inv.get(at..at.checked_add(16 * w)?)
    }

    /// The drawn rows use only known characters and fit the picture.
    #[test]
    fn rows_fit() {
        assert_eq!(KEY.len(), COLOURS.len());
        assert!(!COLOURS.contains(&CLEAR) && !COLOURS.contains(&SHADOW));
        let rows = OWN.iter().chain(&MODIFIED).map(|o| (o.1, WIDE, o.2)).chain(REDRAWN.iter().map(|r| (0, WIDE, r.1)))
            .chain(HANDGUNS.iter().chain([&SNAKE, &SNAKE_MOD]).map(|r| (r.left, r.wide, r.own)));
        for (left, wide, rows) in rows {
            assert!(rows.len() <= 16 && rows.iter().all(|r| left + r.len() <= wide && r.bytes().all(|c| c == b' ' || KEY.as_bytes().contains(&c))), "{rows:?}");
        }
    }

    /// The colours of our gun pictures look the same on every screen (2026-12-25: bright blue pixels on a barrel).
    /// Each is a colour of a retail item picture, none turns blue or green, and the dark strip (table 29) makes none lighter.
    #[test]
    fn colours_hold_on_every_screen() {
        let Some((iso, exe)) = files() else { return };
        let d = crate::invdraw::inv_data_with(iso, exe, true, false, true).unwrap();
        let off = crate::invdraw::inv_data_with(iso, exe, true, false, false).unwrap();
        let retail: std::collections::HashSet<u8> = (1..136).filter_map(|t| shown(&off, t)).flatten().copied().collect();
        let kit = ja1logic::guns::KIT_ROW as usize;
        let mut used: Vec<u8> = COLOURS.to_vec();
        used.extend((1..=14).chain([kit]).filter_map(|t| shown(&d, t)).flatten());
        used.extend([&SNAKE, &SNAKE_MOD].iter().flat_map(|r| r.map.iter().map(|m| m.1)));
        used.retain(|&c| c != CLEAR && c != SHADOW);
        used.sort_unstable();
        used.dedup();
        let dark = crate::common(iso).unwrap().remap[29];
        let map = crate::eod::scale_palette(&crate::island::island_map(iso, exe, &[0; 540], &crate::island::guard_marks()).unwrap().1);
        let mut pals: Vec<[u8; 768]> = (0..10).map(|ts| crate::palette(iso, ts).unwrap()).collect();
        pals.push(map);
        for &c in &used {
            assert!(retail.contains(&c), "no retail item picture has colour {c:#x}");
            for (n, pal) in pals.iter().enumerate() {
                let rgb = |c: u8| [0, 1, 2].map(|i| pal[3 * c as usize + i] as i32);
                let light = |c: u8| rgb(c).iter().zip([30, 59, 11]).map(|(v, k)| v * k).sum::<i32>() / 100;
                // the map screens have no dark strip
                for v in [c, dark[c as usize]].into_iter().take(if n < 10 { 2 } else { 1 }) {
                    let [r, g, b] = rgb(v);
                    assert!(b - r.max(g) <= 12 && g - r.max(b) <= 12, "colour {c:#x} shows as {r},{g},{b} in palette {n}");
                }
                assert!(n == 10 || light(dark[c as usize]) <= light(c) + 4, "colour {c:#x} gets lighter in the dark strip, palette {n}");
            }
        }
    }

    /// Our pictures lie in the middle of the box as the retail guns do: at most 1 pixel off to a side and 1.5 rows off.
    #[test]
    fn guns_lie_in_the_middle() {
        let middle = |px: &[u8], wide: usize| {
            let at: Vec<usize> = (0..px.len()).filter(|&i| !matches!(px[i], CLEAR | SHADOW)).collect();
            let ends = |f: &dyn Fn(usize) -> usize| at.iter().map(|&i| f(i)).min().unwrap() + at.iter().map(|&i| f(i)).max().unwrap();
            // twice the distance from the middle
            (ends(&|i| i % wide) as i32 - (wide as i32 - 1), ends(&|i| i / wide) as i32 - 15)
        };
        let good = |(x, y): (i32, i32)| x.abs() <= 2 && (-3..=1).contains(&y);
        for o in OWN.iter().chain(&MODIFIED) {
            let m = middle(&drawn(WIDE, o.1, o.2), WIDE);
            assert!(good(m), "gun {}: {m:?}", o.0);
        }
        let Some((iso, exe)) = files() else { return };
        for on in [false, true] {
            let d = crate::invdraw::inv_data_with(iso, exe, true, false, on).unwrap();
            for t in 1..=14 {
                let px = shown(&d, t).unwrap();
                let m = middle(px, px.len() / 16);
                assert!(good(m), "item {t}, gun_art {on}: {m:?}");
            }
        }
    }

    /// Option `gun_art` changes the pictures of items 1..=14 and nothing else: the own guns, the other items, the item
    /// rows, names and texts stay. The bank pictures belong to one item each.
    #[test]
    fn gun_art_changes_the_14_guns_only() {
        let Some((iso, exe)) = files() else { return };
        let get = |on| crate::invdraw::inv_data_with(iso, exe, true, false, on).unwrap();
        let (off, on) = (get(false), get(true));
        assert!(off.item_types == on.item_types && off.inv_off == on.inv_off && off.quotes == on.quotes && off.weapons == on.weapons);
        let mut rest = off.inv.clone();
        for t in 1..=14usize {
            let (at, w) = place(&off, t).unwrap();
            assert_eq!(w, if t < 5 { 30 } else { 42 });
            assert_ne!(off.inv[at..at + 16 * w], on.inv[at..at + 16 * w], "{t}");
            rest[at..at + 16 * w].copy_from_slice(&on.inv[at..at + 16 * w]);
            let users = (0..136).filter(|&u| off.item_types[12 * u + 4] == off.item_types[12 * t + 4]).count();
            assert_eq!(users, 1, "{t}");
        }
        assert!(rest == on.inv, "gun_art changes more than the 14 pictures");
        let sums: Vec<u32> = (1..=14).map(|t| fnv(shown(&on, t).unwrap())).collect();
        assert_eq!(sums, [2900618534, 1905564020, 4175329673, 2844072349, 2432372878, 4073645483, 1171664958, 2864652730, 1335792166,
            2847238950, 3684817016, 362935738, 514807357, 1842888227], "a picture is not the approved one");
    }

    /// Each gun of ours has its own picture, the same for both boxes of the Python. Without the Deadly Games pictures
    /// the Uzi shows its base gun and the Python the long retail revolver.
    #[test]
    fn own_guns_have_pictures() {
        let Some((iso, exe)) = files() else { return };
        let bare = crate::invdraw::inv_data_with(iso, exe, true, false, false).unwrap();
        let first = UZI_TYPE as usize;
        let mut d = (*bare).clone();
        for (k, g) in GUNS.iter().enumerate() {
            let want = if g.id == UZI_ID { g.base as usize } else if g.id == SNAKE_ID { LONG_REVOLVER } else { first + k };
            assert_eq!(shown(&bare, first + k), shown(&bare, want), "{}", g.name);
            assert_eq!(want >= first, bare.item_types[12 * (first + k) + 4] as usize == first + k, "{}", g.name);
            d.item_types[12 * (first + k) + 4] = d.item_types[12 * g.base as usize + 4];
        }
        let kit = ja1logic::guns::KIT_ROW as usize;
        assert_eq!(fnv(shown(&d, kit).unwrap()), 3197951356, "the gun kit is not the approved picture");
        assert!(d.inv_off.len() == kit + 1 && d.item_types.len() == 12 * (kit + 1));
        d.inv_off.truncate(first);
        d.item_types.truncate(12 * kit);
        let dg: Vec<u8> = (0..16 * WIDE).map(|i| match i % WIDE { 14 => SHADOW, x if x > 14 => 0xE0, _ => CLEAR }).collect();
        add_pictures(&mut d, [Some(dg.clone()), None], Some(dg.clone()));
        assert_eq!(shown(&d, first), Some(&dg[..]));
        let snakes: Vec<usize> = (0..GUNS.len()).filter(|&k| GUNS[k].id == SNAKE_ID).map(|k| first + k).collect();
        assert!(shown(&d, snakes[0]) == shown(&d, snakes[1]) && shown(&d, snakes[0]) != shown(&bare, snakes[0]));
        for (k, g) in GUNS.iter().enumerate() {
            let p = shown(&d, first + k).unwrap();
            assert!(p.len() == 16 * WIDE && p.contains(&SHADOW), "{}", g.name);
            let same = (0..GUNS.len()).filter(|&j| shown(&d, first + j) == Some(p)).count();
            assert_eq!(same, if g.id == SNAKE_ID { 2 } else { 1 }, "{}", g.name);
        }
        // a picture of another size is not taken
        let mut e = (*bare).clone();
        e.inv_off.truncate(first);
        e.item_types.truncate(12 * kit);
        add_pictures(&mut e, [Some(vec![1; 10]), None], Some(vec![1; 10]));
        assert_eq!(shown(&e, first), shown(&bare, first));
        let sums: Vec<u32> = (0..GUNS.len()).map(|k| fnv(shown(&d, first + k).unwrap())).collect();
        assert_eq!(sums, [3543073669, 767342336, 1896335482, 3996075461, 3126360392, 3126360392, 1875400701, 2684474734, 2918924469,
            371326539, 3641459856], "a picture is not the approved one");
        // Insert #16340 part 2: the Modified guns; the Uzi takes UZIMOD.PIC, without it the picture of the plain Uzi
        let n = GUNS.len();
        assert_eq!(shown(&d, first + n), shown(&d, first), "no UZIMOD.PIC");
        let mut f = (*bare).clone();
        f.inv_off.truncate(first);
        f.item_types.truncate(12 * kit);
        let steel: Vec<u8> = dg.iter().map(|&c| if c == 0xE0 { 0xE4 } else { c }).collect();
        for (k, g) in ja1logic::guns::rows().enumerate() {
            f.item_types[12 * (first + k) + 4] = f.item_types[12 * g.base as usize + 4];
        }
        add_pictures(&mut f, [Some(dg.clone()), Some(steel.clone())], Some(dg.clone()));
        assert!(shown(&f, first) == Some(&dg[..]) && shown(&f, first + n) == Some(&steel[..]));
        let mods: Vec<usize> = ja1logic::guns::MODS.iter().enumerate().filter(|(k, g)| GUNS.get(*k) != Some(g)).map(|x| x.0).collect();
        for &k in &mods {
            let plain = if k < n { first + k } else { ja1logic::guns::SHOTGUN as usize };
            assert_ne!(shown(&f, first + n + k), shown(&f, plain), "{}", ja1logic::guns::MODS[k].name);
        }
        let sums: Vec<u32> = mods.iter().filter(|&&k| k != 0).map(|&k| fnv(shown(&f, first + n + k).unwrap())).collect();
        assert_eq!(sums, [3609756939, 3558218030, 1862806109, 2592762570, 2592762570, 8774343, 290730088, 1217548786, 453885479,
            1028729625], "a Modified picture is not the approved one");
    }

    /// Insert #16345 part 5: the ground sprites have the approved pixels, only colours of the retail gun sprites, and one
    /// sprite per gun (both rows of the Python share one). Without UZI.SPR only the Uzi's place is empty.
    #[test]
    fn own_guns_have_ground_sprites() {
        let uzi = vec![Px { row: 6, col: 6, val: 1 }];
        let (with, without) = (ground_sprites(Some(uzi.clone())), ground_sprites(None));
        assert_eq!((with.len(), without.len()), (GUNS.len() + 2, GUNS.len() + 2));
        assert_eq!([7, 8, 9, 10, 12].map(ground_place), [None, Some(GUNS.len()), Some(GUNS.len() + 1), None, Some(GUNS.len() + 1)]);
        assert!(with[GUNS.len()..] == without[GUNS.len()..]);
        for (k, g) in GUNS.iter().enumerate() {
            assert_eq!(with.iter().filter(|s| **s == with[k]).count(), if g.id == SNAKE_ID { 2 } else { 1 }, "{}", g.name);
            if g.id == UZI_ID {
                assert!(with[k] == uzi && without[k].is_empty());
            } else {
                assert!(with[k] == without[k] && !with[k].is_empty(), "{}", g.name);
            }
        }
        // bad hex would drop a pixel: every token is `..` or a colour
        let mut tokens = GROUND.iter().map(|g| g.1).chain(GROUND_RETAIL).flatten().flat_map(|r| r.2.split(' '));
        assert!(tokens.all(|c| c == ".." || u8::from_str_radix(c, 16).is_ok_and(|v| v != CLEAR)));
        // the sums come from the approved list (ground9.txt), row, column and colour of each pixel; the Python is the old one
        let sums: Vec<u32> = with[1..].iter().map(|v| fnv(&v.iter().flat_map(|p| [p.row as u8, p.col as u8, p.val]).collect::<Vec<_>>())).collect();
        assert_eq!(sums, [1629200303, 17308770, 931533824, 170876723, 170876723, 1591791169, 2800490516, 2015520806, 2200464968, 3620534025, 976693802, 3245084315], "a ground sprite is not the approved one");
        let Some((iso, _)) = files() else { return };
        let c = crate::common(iso).unwrap();
        let t = crate::tileset_data(iso, c.tileset(38)).unwrap();
        let retail: std::collections::HashSet<u8> = t.items[..UZI_TYPE as usize].iter().flatten().map(|p| p.val).collect();
        assert!(with.iter().flatten().all(|p| retail.contains(&p.val)), "a colour that no retail item sprite has");
    }
}
