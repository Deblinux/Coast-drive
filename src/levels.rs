//! World Tour lineare 1..50. Ogni riga definisce identita', colori, disposizione e guida di una tappa.
//! `time` sono i tempi di riferimento (Normale, Difficile, Hardcore) misurati con partenza lanciata;
//! il margine concesso sopra il riferimento e' in `Difficulty::tuning`.
use crate::sprites::mix;

pub const COUNT: usize = 50;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Theme { Beach, City, Canyon, Alpine, Desert, Highway, Cliffs, Storm, Lagoon, Snow, Industrial, Autumn }

impl Theme {
    pub fn yellow(self) -> bool {
        matches!(self, Theme::Alpine | Theme::Canyon | Theme::Desert | Theme::Autumn)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood { Dawn, Morning, Day, Noon, Sunset, Dusk, Night, Fog, Storm }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Palette {
    pub sky_top: u32,
    pub sky_low: u32,
    pub sea: u32,
    pub road: u32,
    pub edge: u32,
    pub ground: u32,
}

/// Qualita' dell'aria a una data distanza: colore di nebbia, intensita', desaturazione e temperatura.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Air {
    pub fog: u32,
    pub haze: f32,
    pub desat: f32,
    pub temp: (i32, i32, i32),
}

/// Come sono disposti gli oggetti a bordo strada.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Layout {
    pub gap: f32,    // distanziamento (1 = normale)
    pub arr: u8,     // 0 standard, 1 specchiato, 2 a gruppi, 3 alternato
    pub extra: Kind, // oggetto caratteristico
    pub every: i32,  // ogni quanti passi compare
}

pub struct Level {
    pub id: u8,
    pub name: &'static str,
    pub sector: u8,
    pub theme: Theme,
    pub mood: Mood,
    pub pal: Palette,
    pub layout: Layout,
    pub width: f32,
    pub twist: f32,
    pub shore: Option<f32>,
    pub rails: (bool, bool),
    pub lanes: &'static [f32], // frazioni della semilarghezza, 0 = linea centrale
    pub length: f32,
    pub curve: f32,
    pub hill: f32,
    pub traffic: usize,
    pub time: [f32; 3],
    pub seed: u32,
}

const fn pal(sky_top: u32, sky_low: u32, sea: u32, road: u32, edge: u32, ground: u32) -> Palette {
    Palette { sky_top, sky_low, sea, road, edge, ground }
}

#[allow(clippy::too_many_arguments)]
const fn row(id: u8, name: &'static str, sector: u8, theme: Theme, mood: Mood, pal: Palette, layout: Layout,
    width: f32, twist: f32, shore: Option<f32>, rails: (bool, bool), lanes: &'static [f32],
    length: f32, curve: f32, hill: f32, traffic: usize, time: [f32; 3], seed: u32) -> Level {
    Level { id, name, sector, theme, mood, pal, layout, width, twist, shore, rails, lanes, length, curve, hill, traffic, time, seed }
}

#[rustfmt::skip]
pub static LEVELS: [Level; COUNT] = [
    row(1, "PALM BEACH", 1, Theme::Beach, Mood::Day,
        pal(0x1E5BDD, 0x9CDAEE, 0x1477BB, 0x6B6C71, 0xD83030, 0xE5D486),
        Layout { gap: 1.0, arr: 0, extra: Kind::Board(0), every: 4 },
        4.1, 0.83, Some(9.8), (false, false), &[0.33],
        2570.0, 0.39, 0.2, 7, [36.8, 37.7, 41.1], 1231),
    row(2, "SUNSET HIGHWAY", 1, Theme::Highway, Mood::Sunset,
        pal(0x452064, 0xFF8348, 0x000000, 0x694841, 0x485990, 0x9A7739),
        Layout { gap: 0.9, arr: 1, extra: Kind::Tree(2), every: 9 },
        5.45, 0.53, None, (true, true), &[0.0, 0.5],
        2594.0, 0.27, 0.23, 13, [38.6, 40.8, 41.5], 9150),
    row(3, "CARGO PORT", 1, Theme::Industrial, Mood::Morning,
        pal(0x368BD2, 0xCDE4F2, 0x4E6A6F, 0x5E5958, 0xEE6D98, 0x8D857B),
        Layout { gap: 1.22, arr: 2, extra: Kind::Board(0), every: 7 },
        5.15, 0.75, Some(10.0), (false, false), &[],
        2638.0, 0.51, 0.1, 9, [37.7, 38.5, 38.5], 7096),
    row(4, "PINE PASS", 1, Theme::Alpine, Mood::Dusk,
        pal(0x171B4D, 0xCC6A8A, 0x000000, 0x373041, 0x725926, 0x2A3931),
        Layout { gap: 1.3, arr: 3, extra: Kind::House(3), every: 5 },
        3.0, 1.59, None, (true, true), &[0.33],
        2662.0, 1.07, 0.83, 4, [42.6, 42.7, 42.1], 5042),
    row(5, "BLUE LAGOON", 1, Theme::Lagoon, Mood::Day,
        pal(0x207EE9, 0xA8DDFF, 0x11D7BC, 0x76756A, 0x20C0D0, 0x529841),
        Layout { gap: 0.7, arr: 0, extra: Kind::House(3), every: 10 },
        3.65, 1.07, Some(4.6), (false, false), &[0.5],
        2696.0, 0.68, 0.21, 7, [36.4, 41.5, 42.2], 2988),
    row(6, "EAGLE PEAK", 2, Theme::Alpine, Mood::Sunset,
        pal(0x462674, 0xFD9A47, 0x000000, 0x6B4E47, 0x914E2B, 0x606C39),
        Layout { gap: 1.3, arr: 2, extra: Kind::Board(2), every: 8 },
        3.0, 1.76, None, (false, true), &[0.33],
        2680.0, 1.11, 0.96, 5, [46.4, 42.7, 41.6], 934),
    row(7, "CORAL KEYS", 2, Theme::Lagoon, Mood::Morning,
        pal(0x3491CB, 0xC7DAEB, 0x22C4A3, 0x7C7C6F, 0x8C4FC5, 0x609A4A),
        Layout { gap: 0.7, arr: 3, extra: Kind::Rock(2), every: 6 },
        3.65, 1.19, Some(7.6), (false, true), &[0.5],
        2714.0, 0.69, 0.25, 7, [38.7, 42.3, 44.8], 8853),
    row(8, "HARBOR CITY", 2, Theme::City, Mood::Noon,
        pal(0x083FC8, 0x80E2F8, 0x383381, 0x6F6B72, 0xF14744, 0xA095A0),
        Layout { gap: 0.78, arr: 0, extra: Kind::Palm(0), every: 4 },
        4.45, 0.75, Some(6.6), (false, false), &[0.33],
        2728.0, 0.39, 0.12, 11, [39.7, 39.1, 43.2], 6799),
    row(9, "CORAL CLIFFS", 2, Theme::Cliffs, Mood::Dawn,
        pal(0x5566B4, 0xF6B99A, 0x2E8790, 0x87756E, 0x3E5FA7, 0x837852),
        Layout { gap: 1.15, arr: 1, extra: Kind::Lamp(0), every: 9 },
        3.15, 1.3, Some(4.1), (false, true), &[0.33],
        2742.0, 0.92, 0.7, 7, [48.3, 47.6, 47.9], 4745),
    row(10, "MAPLE TRAIL", 2, Theme::Autumn, Mood::Day,
        pal(0x1D86D6, 0x9CC5ED, 0x000000, 0x605C62, 0xE86090, 0xA26A3B),
        Layout { gap: 1.0, arr: 2, extra: Kind::House(3), every: 7 },
        3.55, 1.58, None, (false, false), &[],
        2776.0, 0.93, 0.78, 7, [38.9, 46.6, 43.2], 2691),
    row(11, "GULL HEADLAND", 3, Theme::Cliffs, Mood::Noon,
        pal(0x084ECA, 0x7ACEEC, 0x229BB5, 0x877F7C, 0x363E44, 0x919D6A),
        Layout { gap: 1.15, arr: 0, extra: Kind::House(3), every: 5 },
        3.5, 1.32, Some(5.2), (false, false), &[0.0, 0.5],
        2790.0, 0.99, 0.7, 8, [41.9, 44.2, 44.5], 637),
    row(12, "CHESTNUT WOODS", 3, Theme::Autumn, Mood::Morning,
        pal(0x328AC3, 0xCCE0F0, 0x000000, 0x6B676A, 0xD06627, 0x9D7443),
        Layout { gap: 1.0, arr: 1, extra: Kind::Rock(0), every: 10 },
        3.55, 1.46, None, (false, true), &[],
        2814.0, 1.0, 0.85, 8, [41.3, 46.5, 48.7], 8556),
    row(13, "DUNE SEA", 3, Theme::Desert, Mood::Dusk,
        pal(0x161D4A, 0xBD627A, 0x000000, 0x493847, 0x55302E, 0x896249),
        Layout { gap: 0.9, arr: 2, extra: Kind::House(3), every: 8 },
        4.55, 0.78, None, (false, false), &[0.0],
        2888.0, 0.48, 0.62, 7, [38.7, 45.3, 42.8], 6502),
    row(14, "FROST COAST", 3, Theme::Snow, Mood::Dawn,
        pal(0x5354AE, 0xFFAFA0, 0x52577F, 0x756672, 0x8846A7, 0xDACDD4),
        Layout { gap: 1.22, arr: 3, extra: Kind::House(3), every: 6 },
        4.05, 1.08, Some(6.8), (false, false), &[0.5],
        2862.0, 0.79, 0.6, 8, [39.5, 43.8, 45.4], 4448),
    row(15, "RED CANYON", 3, Theme::Canyon, Mood::Sunset,
        pal(0x3F2167, 0xEB8D42, 0x000000, 0x865C4D, 0xCA372B, 0xB96B3C),
        Layout { gap: 1.3, arr: 0, extra: Kind::Board(1), every: 4 },
        3.8, 1.16, None, (false, false), &[0.33],
        2916.0, 0.92, 0.98, 10, [45.7, 45.5, 49.6], 2394),
    row(16, "ICE HARBOR", 4, Theme::Snow, Mood::Storm,
        pal(0x1E2429, 0x757E8E, 0x24464E, 0x3B414A, 0x7B5B1F, 0x7D858B),
        Layout { gap: 1.22, arr: 2, extra: Kind::Lamp(0), every: 9 },
        3.9, 1.04, Some(7.5), (false, true), &[0.5],
        2930.0, 0.82, 0.62, 8, [39.9, 43.1, 46.3], 340),
    row(17, "COPPER GORGE", 4, Theme::Canyon, Mood::Noon,
        pal(0x075FBA, 0x7CC2F0, 0x000000, 0x85766E, 0x47B864, 0xDB8A5D),
        Layout { gap: 1.3, arr: 3, extra: Kind::Pine(0), every: 7 },
        3.6, 1.16, None, (false, true), &[0.33],
        2934.0, 0.98, 1.06, 9, [45.4, 49.0, 49.3], 8259),
    row(18, "STORM CAPE", 4, Theme::Storm, Mood::Storm,
        pal(0x20242C, 0x6A7580, 0x1D343E, 0x2B3235, 0x1A2027, 0x2E3833),
        Layout { gap: 0.7, arr: 0, extra: Kind::Lamp(0), every: 5 },
        3.2, 1.33, Some(5.4), (false, true), &[],
        2998.0, 1.17, 0.91, 11, [47.8, 50.7, 53.5], 6205),
    row(19, "SANDY BAY", 4, Theme::Beach, Mood::Day,
        pal(0x1F7BE1, 0xA8DCFF, 0x14A3BF, 0x76747B, 0xC85818, 0xD9BA7F),
        Layout { gap: 0.78, arr: 1, extra: Kind::Rock(2), every: 10 },
        3.75, 1.07, Some(10.0), (false, true), &[],
        3012.0, 0.48, 0.26, 11, [40.5, 48.4, 49.4], 4151),
    row(20, "AMBER MILES", 4, Theme::Highway, Mood::Sunset,
        pal(0x312167, 0xFFBD48, 0x000000, 0x745651, 0x914E2B, 0x9C663A),
        Layout { gap: 1.15, arr: 2, extra: Kind::Board(1), every: 8 },
        5.45, 0.64, None, (false, true), &[0.0],
        3026.0, 0.38, 0.3, 17, [42.4, 47.8, 43.8], 2097),
    row(21, "SHELL COAST", 5, Theme::Beach, Mood::Morning,
        pal(0x37A7D4, 0xD2E4F9, 0x26BCB8, 0x818384, 0xC8A92F, 0xEEC490),
        Layout { gap: 0.78, arr: 0, extra: Kind::House(3), every: 6 },
        3.9, 1.0, Some(9.3), (false, false), &[],
        3050.0, 0.56, 0.23, 11, [45.3, 46.4, 53.2], 43),
    row(22, "DUSK EXPRESS", 5, Theme::Highway, Mood::Dusk,
        pal(0x16194A, 0xBE6382, 0x000000, 0x382F42, 0x206A7F, 0x534334),
        Layout { gap: 1.15, arr: 1, extra: Kind::Pine(0), every: 4 },
        5.8, 0.59, None, (true, false), &[0.0],
        3054.0, 0.39, 0.3, 17, [43.7, 45.9, 44.0], 7962),
    row(23, "STEEL WHARF", 5, Theme::Industrial, Mood::Dawn,
        pal(0x5574B3, 0xF7C89B, 0x5A6A67, 0x62504C, 0xD8902B, 0x8A716A),
        Layout { gap: 1.0, arr: 2, extra: Kind::Rock(0), every: 9 },
        4.8, 0.88, Some(6.6), (false, true), &[0.5],
        3098.0, 0.75, 0.15, 16, [43.4, 46.3, 49.6], 5908),
    row(24, "GRANITE BENDS", 5, Theme::Alpine, Mood::Sunset,
        pal(0x41236B, 0xFF9A48, 0x000000, 0x62473D, 0x548641, 0x606B39),
        Layout { gap: 0.9, arr: 3, extra: Kind::Rock(3), every: 7 },
        3.2, 1.91, None, (true, false), &[0.33],
        3122.0, 1.43, 1.28, 10, [52.2, 49.9, 51.0], 3854),
    row(25, "MANGROVE DRIVE", 5, Theme::Lagoon, Mood::Fog,
        pal(0x8692A5, 0xCAD3D6, 0x42B2C0, 0x8E918B, 0x4E555D, 0x659D67),
        Layout { gap: 1.22, arr: 0, extra: Kind::Board(2), every: 5 },
        4.15, 1.21, Some(7.3), (false, false), &[0.0, 0.5],
        3176.0, 0.86, 0.35, 12, [43.7, 47.8, 51.2], 1800),
    row(26, "HIGH MEADOW", 6, Theme::Alpine, Mood::Noon,
        pal(0x0764AE, 0x7BBBF0, 0x000000, 0x696E6E, 0x3677D6, 0x52814D),
        Layout { gap: 0.9, arr: 2, extra: Kind::Tree(2), every: 10 },
        3.0, 1.98, None, (true, true), &[0.33],
        3170.0, 1.42, 1.28, 11, [49.0, 49.9, 54.7], 9719),
    row(27, "TIKI ISLAND", 6, Theme::Lagoon, Mood::Sunset,
        pal(0x33236C, 0xF8B946, 0x3DA062, 0x866555, 0xD5596E, 0x7A8739),
        Layout { gap: 1.22, arr: 3, extra: Kind::Lamp(0), every: 8 },
        4.15, 1.22, Some(6.3), (false, true), &[0.0, 0.5],
        3214.0, 0.85, 0.34, 13, [45.6, 50.4, 51.7], 7665),
    row(28, "NEON BOULEVARD", 6, Theme::City, Mood::Night,
        pal(0x040E22, 0x272A67, 0x0B192F, 0x1E1F2B, 0xC0A020, 0x282935),
        Layout { gap: 1.3, arr: 0, extra: Kind::Tree(2), every: 6 },
        4.3, 0.9, Some(9.3), (false, true), &[],
        3228.0, 0.54, 0.17, 18, [44.5, 51.1, 52.3], 5611),
    row(29, "WHITE BLUFFS", 6, Theme::Cliffs, Mood::Noon,
        pal(0x0758BA, 0x81CFFA, 0x21A3A8, 0x958E8A, 0x36D8E6, 0xA0A771),
        Layout { gap: 0.7, arr: 1, extra: Kind::Board(2), every: 4 },
        3.65, 1.35, Some(2.7), (false, true), &[0.0],
        3222.0, 1.14, 0.99, 14, [50.7, 54.6, 54.8], 3557),
    row(30, "HARVEST HILLS", 6, Theme::Autumn, Mood::Morning,
        pal(0x398CDD, 0xD6F0FD, 0x000000, 0x686265, 0xEEA92F, 0xAC8748),
        Layout { gap: 0.78, arr: 2, extra: Kind::Board(0), every: 9 },
        3.4, 1.83, None, (true, true), &[0.0],
        3266.0, 1.34, 1.15, 13, [50.2, 53.1, 53.5], 1503),
    row(31, "ROCK CORNICHE", 7, Theme::Cliffs, Mood::Dusk,
        pal(0x1E174E, 0xC8689B, 0x153961, 0x453C47, 0x512877, 0x58594A),
        Layout { gap: 0.7, arr: 0, extra: Kind::Tree(2), every: 7 },
        3.65, 1.51, Some(3.4), (false, true), &[0.0],
        3270.0, 1.23, 0.89, 13, [50.1, 53.2, 54.0], 9422),
    row(32, "RUSSET FOREST", 7, Theme::Autumn, Mood::Dawn,
        pal(0x4F58A7, 0xFFB7A0, 0x000000, 0x665152, 0xCC3A37, 0x8B6537),
        Layout { gap: 0.78, arr: 1, extra: Kind::Lamp(0), every: 5 },
        3.2, 1.77, None, (false, false), &[0.0],
        3314.0, 1.31, 1.19, 14, [51.6, 55.2, 55.4], 7368),
    row(33, "CACTUS FLATS", 7, Theme::Desert, Mood::Sunset,
        pal(0x3F236D, 0xFFA248, 0x000000, 0x865F50, 0x485990, 0xD4914F),
        Layout { gap: 1.15, arr: 2, extra: Kind::Rock(1), every: 10 },
        3.9, 0.93, None, (false, true), &[0.33],
        3318.0, 0.64, 0.84, 13, [48.2, 51.2, 51.9], 5314),
    row(34, "POLAR BAY", 7, Theme::Snow, Mood::Storm,
        pal(0x1E1F29, 0x6B7B82, 0x23314D, 0x333540, 0x7B3B55, 0x6B7077),
        Layout { gap: 1.0, arr: 3, extra: Kind::Board(1), every: 8 },
        3.55, 1.1, Some(8.7), (false, false), &[0.0, 0.5],
        3352.0, 1.09, 0.7, 15, [50.0, 51.7, 57.5], 3260),
    row(35, "MESA RUN", 7, Theme::Canyon, Mood::Noon,
        pal(0x083FC2, 0x77D0E7, 0x000000, 0x796864, 0xD8B834, 0xCE9858),
        Layout { gap: 0.9, arr: 0, extra: Kind::Rock(2), every: 6 },
        3.45, 1.14, None, (true, true), &[0.0],
        3386.0, 1.15, 1.15, 17, [52.1, 54.9, 51.6], 1206),
    row(36, "WHITE CAPE", 8, Theme::Snow, Mood::Fog,
        pal(0x909DB2, 0xCCD5D8, 0x607B9D, 0x707A80, 0xBE754D, 0xC8CED7),
        Layout { gap: 1.0, arr: 2, extra: Kind::Pine(0), every: 4 },
        4.05, 1.26, Some(6.3), (false, true), &[0.0, 0.5],
        3390.0, 1.04, 0.74, 16, [49.1, 53.6, 53.9], 9125),
    row(37, "RUST VALLEY", 8, Theme::Canyon, Mood::Day,
        pal(0x1E79DF, 0xA8DCFF, 0x000000, 0x5C534B, 0x885030, 0xB66D44),
        Layout { gap: 0.9, arr: 3, extra: Kind::Cactus, every: 9 },
        3.45, 1.11, None, (false, false), &[0.0],
        3434.0, 1.29, 1.19, 18, [53.6, 55.5, 56.7], 7071),
    row(38, "THUNDER POINT", 8, Theme::Storm, Mood::Storm,
        pal(0x20262C, 0x717989, 0x1D3B3F, 0x2B3336, 0x482C6D, 0x2F3833),
        Layout { gap: 1.22, arr: 0, extra: Kind::House(3), every: 7 },
        3.35, 1.49, Some(5.6), (false, false), &[],
        3438.0, 1.48, 1.23, 16, [55.1, 55.0, 57.9], 5017),
    row(39, "GOLDEN SHORE", 8, Theme::Beach, Mood::Sunset,
        pal(0x332268, 0xEFAC43, 0x3F9082, 0x7D6158, 0xCA372B, 0xD09666),
        Layout { gap: 1.3, arr: 1, extra: Kind::Lamp(0), every: 5 },
        3.75, 1.03, Some(9.6), (false, true), &[0.5],
        3482.0, 0.63, 0.3, 18, [48.2, 53.9, 54.3], 2963),
    row(40, "HORIZON LINE", 8, Theme::Highway, Mood::Dusk,
        pal(0x16164A, 0xCB6991, 0x000000, 0x3D3748, 0x203977, 0x5A4A37),
        Layout { gap: 0.7, arr: 2, extra: Kind::House(3), every: 10 },
        5.3, 0.64, None, (true, true), &[0.33],
        3496.0, 0.43, 0.37, 23, [47.8, 53.8, 55.8], 909),
    row(41, "SURF POINT", 9, Theme::Beach, Mood::Dawn,
        pal(0x5067A8, 0xF2BE98, 0x3495A1, 0x807173, 0x4A9050, 0xCAA173),
        Layout { gap: 1.3, arr: 0, extra: Kind::Tree(2), every: 8 },
        3.9, 1.16, Some(8.5), (false, false), &[0.5],
        3520.0, 0.67, 0.35, 18, [49.8, 54.1, 56.5], 8828),
    row(42, "LAST LIGHT", 9, Theme::Highway, Mood::Dusk,
        pal(0x171C4E, 0xB85F7B, 0x000000, 0x382D40, 0x201C2E, 0x4E3C32),
        Layout { gap: 0.7, arr: 1, extra: Kind::Pine(0), every: 6 },
        5.8, 0.7, None, (false, true), &[0.33],
        3574.0, 0.5, 0.39, 25, [46.8, 53.8, 56.0], 6774),
    row(43, "CRANE YARD", 9, Theme::Industrial, Mood::Storm,
        pal(0x1E232A, 0x757F8E, 0x283C40, 0x303233, 0x6B371B, 0x4E4C4B),
        Layout { gap: 0.78, arr: 2, extra: Kind::House(2), every: 4 },
        4.65, 1.03, Some(7.0), (false, false), &[0.0, 0.5],
        3608.0, 0.9, 0.21, 22, [49.3, 56.2, 54.2], 4720),
    row(44, "SUMMIT ROAD", 9, Theme::Alpine, Mood::Noon,
        pal(0x0732B9, 0x7EE3F4, 0x000000, 0x6E6E74, 0xA06744, 0x4F7F59),
        Layout { gap: 1.15, arr: 3, extra: Kind::Lamp(0), every: 9 },
        3.0, 2.29, None, (false, true), &[0.33],
        3632.0, 1.78, 1.79, 17, [60.0, 66.2, 63.8], 2666),
    row(45, "PEARL REEF", 9, Theme::Lagoon, Mood::Morning,
        pal(0x3577D0, 0xD8F4FF, 0x22B6C5, 0x8B857B, 0x8C4FC5, 0x5EB857),
        Layout { gap: 1.0, arr: 0, extra: Kind::Pine(0), every: 7 },
        3.65, 1.44, Some(8.0), (false, false), &[0.0],
        3646.0, 1.06, 0.43, 20, [51.4, 57.8, 61.0], 612),
    row(46, "CHAMOIS RIDGE", 10, Theme::Alpine, Mood::Day,
        pal(0x1E4FDD, 0xA8EFFF, 0x000000, 0x54535B, 0x20C0D0, 0x3D724A),
        Layout { gap: 1.15, arr: 2, extra: Kind::House(3), every: 5 },
        3.2, 2.2, None, (true, false), &[0.33],
        3630.0, 1.88, 1.67, 19, [56.8, 63.7, 65.6], 8531),
    row(47, "FLAMINGO FLATS", 10, Theme::Lagoon, Mood::Sunset,
        pal(0x442572, 0xED9243, 0x3DA88C, 0x7E5D4D, 0xD5861F, 0x75933E),
        Layout { gap: 1.0, arr: 3, extra: Kind::House(3), every: 10 },
        3.5, 1.5, Some(6.7), (false, true), &[0.0],
        3664.0, 1.18, 0.42, 20, [52.7, 59.1, 62.9], 6477),
    row(48, "NIGHT MARINA", 10, Theme::City, Mood::Night,
        pal(0x030C1E, 0x272C66, 0x0A162C, 0x191C27, 0x30A050, 0x262633),
        Layout { gap: 0.9, arr: 0, extra: Kind::Container(0), every: 8 },
        4.3, 0.87, Some(8.4), (false, false), &[0.5],
        3678.0, 0.66, 0.22, 25, [50.3, 58.9, 60.7], 4423),
    row(49, "LIGHTHOUSE WAY", 10, Theme::Cliffs, Mood::Dusk,
        pal(0x161F4A, 0xD36D85, 0x155059, 0x463D48, 0x201C2E, 0x565044),
        Layout { gap: 1.22, arr: 1, extra: Kind::Palm(0), every: 6 },
        3.0, 1.53, Some(2.8), (false, false), &[0.33],
        3732.0, 1.41, 1.1, 21, [56.0, 61.0, 60.5], 2369),
    row(50, "OCTOBER ROAD", 10, Theme::Autumn, Mood::Dawn,
        pal(0x5451AB, 0xFFACA0, 0x000000, 0x614C4E, 0xC05925, 0x97783C),
        Layout { gap: 1.3, arr: 2, extra: Kind::Tree(0), every: 4 },
        3.55, 1.83, None, (true, false), &[0.0, 0.5],
        3736.0, 1.5, 1.38, 21, [55.4, 60.5, 63.3], 315),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Palm(usize), Pine(usize), Tree(usize), Rock(usize), Cactus, Lamp(usize), Board(usize), House(usize), Container(usize), Crane }

#[derive(Clone, Copy)]
pub struct Prop {
    pub x: f32,     // offset laterale (m)
    pub width: f32, // larghezza disegnata (m)
    pub kind: Kind,
}

impl Prop {
    /// Semilarghezza della parte solida.
    pub fn hit(&self) -> f32 {
        match self.kind {
            Kind::Palm(_) => 0.35,
            Kind::Lamp(_) => 0.15,
            Kind::Cactus => 0.5,
            Kind::Tree(_) => 0.45,
            Kind::Crane => 0.8,
            Kind::Pine(_) => self.width * 0.2,
            Kind::Rock(_) | Kind::Board(_) => self.width * 0.42,
            Kind::House(_) | Kind::Container(_) => self.width * 0.45,
        }
    }
}

impl Level {
    /// Avanzamento nella campagna: 0.0 (tappa 1) .. 1.0 (tappa 50).
    pub fn progress(&self) -> f32 {
        (self.id - 1) as f32 / (COUNT - 1) as f32
    }

    pub fn step(&self) -> f32 {
        let base = match self.theme { Theme::Alpine | Theme::Autumn => 9.0, Theme::City => 17.0, _ => 20.0 };
        base * self.layout.gap
    }

    /// Foschia alla distanza z (0 = nitido).
    pub fn haze(&self, z: f32) -> f32 {
        if self.mood == Mood::Fog {
            ((z - 12.0) / 90.0).clamp(0.0, 0.9)
        } else {
            ((z - 50.0) / 260.0).clamp(0.0, 0.8)
        }
    }

    /// Colore e intensita' con cui velare gli sprite (notte, crepuscolo, nebbia).
    pub fn tint(&self, z: f32) -> (u32, f32) {
        let haze = self.haze(z);
        let (color, dark) = match self.mood {
            Mood::Night => (0x0C1030, 0.38),
            Mood::Dusk => (0x301840, 0.22),
            Mood::Storm => (0x283038, 0.2),
            _ => (self.pal.sky_low, 0.0),
        };
        if haze > dark { (self.pal.sky_low, haze) } else { (color, dark) }
    }

    /// Nebbia, desaturazione e temperatura colore coerenti con tema e ora della tappa.
    pub fn air(&self, z: f32) -> Air {
        let t = ((z - 18.0) / 190.0).clamp(0.0, 1.0);
        let (tint, desat, temp) = match self.theme {
            Theme::Beach => (0xF6E4C0, 0.16, (6, 2, -6)),      // sabbia e salsedine calda
            Theme::Lagoon => (0xC2E8DC, 0.10, (-2, 3, 2)),     // umidita' tropicale
            Theme::Cliffs => (0xC2D6E2, 0.22, (-5, 0, 6)),     // brezza marina fresca
            Theme::Storm => (0x788692, 0.38, (-7, -2, 5)),     // cielo di tempesta
            Theme::Snow => (0xE2ECF6, 0.30, (-5, 0, 9)),       // bianco ghiacciato
            Theme::City => (0x8494B8, 0.20, (-4, -1, 7)),      // cemento e luci notturne
            Theme::Industrial => (0xBCB8AE, 0.24, (2, 0, -2)), // smog portuale
            Theme::Highway => (0xDECAB4, 0.14, (4, 0, -4)),    // polvere d'asfalto
            Theme::Canyon => (0xE8AC78, 0.18, (9, 2, -8)),     // polvere rossa
            Theme::Desert => (0xF2D29C, 0.20, (8, 3, -9)),     // sabbia rovente
            Theme::Alpine => (0xC4DCEA, 0.14, (-4, 1, 6)),     // aria di montagna
            Theme::Autumn => (0xE2C6A2, 0.16, (6, 1, -5)),     // foschia autunnale
        };
        let (mood_tint, mood_haze, mood_desat, mood_temp) = match self.mood {
            Mood::Dawn | Mood::Sunset => (0xFFC090, 0.05, 0.04, (5, 0, -5)),
            Mood::Dusk => (0x70446C, 0.09, 0.10, (2, -2, 6)),
            Mood::Night => (0x18244A, 0.13, 0.16, (-4, -1, 8)),
            Mood::Fog => (0xE6EEF2, 0.22, 0.24, (-2, 0, 3)),
            Mood::Storm => (0x6C7886, 0.15, 0.14, (-4, -1, 5)),
            _ => (self.pal.sky_low, 0.0, 0.0, (0, 0, 0)),
        };
        let mood_mix = if matches!(self.mood, Mood::Day | Mood::Noon | Mood::Morning) { 0.0 } else { 0.35 };
        let fog = mix(mix(self.pal.sky_low, tint, 0.55), mood_tint, mood_mix);
        let haze = (t * (mood_haze + 0.055)).clamp(0.0, 0.30);
        let desat = ((desat + mood_desat) * (0.15 + 0.85 * t)).min(0.55);
        let k = 0.3 + 0.7 * t;
        let temp = ((temp.0 + mood_temp.0) as f32 * k, (temp.1 + mood_temp.1) as f32 * k, (temp.2 + mood_temp.2) as f32 * k);
        Air { fog, haze, desat, temp: (temp.0 as i32, temp.1 as i32, temp.2 as i32) }
    }

    /// Oggetti presenti alla distanza `i * step()` (deterministico per `seed`).
    pub fn props(&self, i: i32) -> Vec<Prop> {
        let n = crate::sprites::hash(i, self.seed as i32) as usize;
        let j = (n % 5) as f32 * 0.6;
        let road = self.width;
        let (left, right) = (-road - 2.6 - j, road + 2.6 + j);
        let mut out = Vec::new();
        let mut put = |x, kind, width| out.push(Prop { x, kind, width });
        match self.theme {
            Theme::Beach => {
                if i % 11 == 5 { put(left, Kind::Board(2), 4.0); } else { put(left - j, Kind::Palm(n % 2), 4.6 + j * 0.4); }
                if i % 3 == 0 { put(right, Kind::Palm(1), 5.0); }
            }
            Theme::Lagoon => {
                put(left - j, Kind::Palm(n % 2), 4.0 + j);
                if i % 2 == 0 { put(right - 0.5, Kind::Palm((n / 3) % 2), 3.8); }
                put(left - 8.0, Kind::Tree(2), 5.0);
            }
            Theme::City => {
                put(left - 6.0, Kind::House(n % 3), 6.0 + j);
                if i % 2 == 0 {
                    put(-road - 1.2, Kind::Lamp(0), 2.8);
                    put(road + 1.2, Kind::Lamp(1), 2.8);
                }
                if i % 7 == 3 { put(left - 0.5, Kind::Board(n % 3), 4.0); }
            }
            Theme::Industrial => {
                put(left - 3.0, Kind::Container(n % 2), 5.0 + j);
                if n % 4 == 0 { put(left - 10.0, Kind::Crane, 9.0); }
                if i % 3 == 0 { put(road + 1.3, Kind::Lamp(1), 2.8); }
            }
            Theme::Cliffs | Theme::Storm => {
                // scogliere chiare dove il nome lo richiede
                let rock = if self.theme == Theme::Storm { 0 } else if self.name.starts_with("WHITE") { 3 } else { 1 };
                put(left - 2.0, Kind::Rock(rock), 7.0 + j * 2.0);
                if n % 4 == 0 { put(left - 9.0, Kind::Pine(0), 4.0); }
            }
            Theme::Alpine => {
                put(left - j, Kind::Pine(0), 3.8 + j * 0.5);
                put(right + j, Kind::Pine(0), 3.4 + j * 0.6);
                put(left - 7.0 - j, Kind::Pine(0), 4.5);
                if n % 9 == 0 { put(right - 0.5, Kind::Rock(0), 3.0); }
            }
            Theme::Autumn => {
                put(left - j, Kind::Tree(n % 2), 4.2 + j * 0.5);
                put(right + j, Kind::Tree((n / 5) % 2), 4.0);
                put(left - 8.0, Kind::Pine(0), 4.5);
            }
            Theme::Snow => {
                put(left - j, Kind::Pine(1), 3.6 + j * 0.5);
                if i % 2 == 0 { put(right, Kind::Pine(1), 3.2); }
                if n % 7 == 0 { put(left - 6.0, Kind::Rock(3), 6.0); }
            }
            Theme::Highway => {
                if i % 2 == 0 {
                    put(-road - 1.5, Kind::Lamp(0), 3.2);
                    put(road + 1.5, Kind::Lamp(1), 3.2);
                }
                if i % 6 == 1 { put(if n % 2 == 0 { left - 3.0 } else { right + 3.0 }, Kind::Board(n % 3), 7.0); }
            }
            Theme::Canyon => {
                put(left - 2.0 - j * 2.0, Kind::Rock(1), 5.0 + j * 2.5);
                if n % 2 == 0 { put(right + j, Kind::Cactus, 2.2); } else { put(right + 6.0, Kind::Rock(1), 6.0); }
            }
            Theme::Desert => {
                if n % 3 != 0 { put(left - j * 2.0, Kind::Cactus, 1.8 + j * 0.3); }
                if n % 4 == 1 { put(right + j * 2.0, Kind::Cactus, 2.4); }
                if n % 8 == 0 { put(right + 3.0, Kind::Rock(2), 4.0); }
                if i % 13 == 6 { put(left, Kind::Board(n % 3), 4.0); }
            }
        }
        // disposizione della tappa: 1 specchiata (solo senza mare), 2 a gruppi, 3 alternata
        match self.layout.arr {
            1 if self.shore.is_none() => {
                for p in &mut out {
                    p.x = -p.x;
                    if let Kind::Lamp(v) = p.kind {
                        p.kind = Kind::Lamp(1 - v);
                    }
                }
            }
            2 => out.retain(|p| (i / 5) % 2 == 0 || p.x < 0.0),
            3 => out.retain(|p| (p.x < 0.0) == (i % 2 == 0)),
            _ => {}
        }
        // oggetto caratteristico, sempre sul lato terra
        if i % self.layout.every == 1 {
            let kind = self.layout.extra;
            let width = match kind {
                Kind::Crane => 8.0,
                Kind::House(_) | Kind::Container(_) => 5.5,
                Kind::Lamp(_) => 2.8,
                Kind::Cactus => 2.2,
                _ => 3.8,
            };
            let x = -road - 2.4 - width * 0.3;
            // fa posto: niente sovrapposizioni con la scenografia di base
            out.retain(|p| (p.x - x).abs() > width * 0.5);
            out.push(Prop { x, width, kind });
        }
        out
    }
}
