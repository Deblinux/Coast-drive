//! Rasterizzatore CPU: cielo, mare e asfalto per pixel, sprite scalati con trasparenza.
use crate::font::glyph;
use crate::game::{Run, COLORS};
use crate::levels::{Kind, Level, LEVELS};
use crate::road::{View, CAM_H, PLAYER_W, PLAYER_Z, RAIL_OFFSET};
use crate::sprites::{self, mix, Mips};
use crate::scenery::is_wet;
use crate::levels::{Mood, Theme, COUNT};
use std::rc::Rc;

pub(crate) struct Art {
    players: Vec<Vec<Mips>>,
    traffic: Vec<(u32, Mips)>,
    palms: [Vec<Mips>; 2],
    houses: Vec<Mips>,
    pub(crate) clouds: Vec<Mips>,
    pub(crate) noise: Vec<u8>,
    pines: [Vec<Mips>; 2],
    rocks: [Vec<Mips>; 4],
    trees: [Vec<Mips>; 3],
    containers: [Mips; 2],
    crane: Mips,
    cactus: Vec<Mips>,
    lamps: [Mips; 2],
    boards: Vec<Mips>,
}

pub struct Renderer {
    pub w: usize,
    pub h: usize,
    pub buf: Vec<u32>,
    pub(crate) clip: (i32, i32),
    pub(crate) art: Rc<Art>,
    pub(crate) fx: bool,      // effetti extra (spenti in --low)
    pub(crate) ultra: bool,   // dettagli solo di ULTRA
    pub(crate) sun_x: f32,    // posizione del sole: orienta ombre e riflessi
    vignette: Vec<u16>,       // luminosita' 0..256 per pixel
}

enum Item<'a> {
    Scenery(&'a Mips, f32),
    Rail(f32),
    Car(u32),
    Player,
}

/// Ritocco per-sprite: rilievo luce/ombra, rollio/beccheggio e gradazione atmosferica.
#[derive(Clone, Copy, Default)]
struct SpriteFx {
    relief: f32,
    roll: f32,
    pitch: f32,
    jx: f32,
    jy: f32,
    desat: f32,
    temp: (i32, i32, i32),
}

impl Renderer {
    pub fn new(w: usize, h: usize) -> Self {
        let ultra = w >= 900;
        sprites::DETAIL.store(if ultra { 2 } else { 1 }, std::sync::atomic::Ordering::Relaxed);
        let art = Art {
            players: [0xE01818, 0x10A8D8].iter().map(|&c| [-1.0, 0.0, 1.0].iter().map(|&l| sprites::car(c, l)).collect()).collect(),
            traffic: COLORS.iter().map(|&c| (c, sprites::car(c, 0.0))).collect(),
            palms: [1.0, -1.0].map(|d| (0..3).map(|k| sprites::palm(d, k * 2 + (d > 0.0) as i32)).collect()),
            houses: [0xC86450, 0xD8C0A0, 0x6878A0].iter().enumerate().map(|(i, &c)| sprites::building(c, i as i32 + 1)).chain([sprites::cabin()]).collect(),
            clouds: (0..3).map(sprites::cloud).collect(),
            noise: sprites::noise_tex(),
            pines: [false, true].map(|snow| (0..3).map(|k| sprites::pine(snow, k)).collect()),
            rocks: [0x8C8880, 0xB85830, 0xC89860, 0xC8D4E4].map(|c| (0..3).map(|k| sprites::rock(c, k)).collect()),
            trees: [(0xF8B838, 0x903818), (0xF06028, 0x581414), (0x78C040, 0x14481C)].map(|(a, b)| (0..3).map(|k| sprites::tree(a, b, k)).collect()),
            containers: [sprites::containers(1), sprites::containers(2)],
            crane: sprites::crane(),
            cactus: (0..4).map(sprites::cactus).collect(),
            lamps: [sprites::lamp(1.0), sprites::lamp(-1.0)],
            boards: [("COAST", 0xD02860), ("TURBO", 0x1060C0), ("SURF", 0x108868)].iter().map(|&(t, c)| sprites::billboard(t, c)).collect(),
        };
        let vignette = (0..w * h)
            .map(|i| {
                let dx = (i % w) as f32 / w as f32 * 2.0 - 1.0;
                let dy = (i / w) as f32 / h as f32 * 2.0 - 1.0;
                (256.0 - ((dx * dx + dy * dy - 0.55).max(0.0) * 62.0)) as u16
            })
            .collect();
        Renderer { w, h, buf: vec![0; w * h], clip: (0, h as i32), art: Rc::new(art), fx: w >= 400, ultra, sun_x: 0.0, vignette }
    }

    pub(crate) fn blend(&mut self, x: i32, y: i32, c: u32, a: f32) {
        if x >= 0 && x < self.w as i32 && y >= self.clip.0 && y < self.clip.1 {
            let i = y as usize * self.w + x as usize;
            self.buf[i] = mix(self.buf[i], c, a.clamp(0.0, 1.0));
        }
    }

    pub(crate) fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (x0, x1) = (x.max(0), (x + w).min(self.w as i32));
        if x0 < x1 {
            for row in y.max(self.clip.0)..(y + h).min(self.clip.1) {
                let base = row as usize * self.w;
                self.buf[base + x0 as usize..base + x1 as usize].fill(c);
            }
        }
    }

    /// Disco morbido (fumo, bagliori).
    pub(crate) fn glow(&mut self, cx: f32, cy: f32, r: f32, c: u32, strength: f32) {
        for y in ((cy - r) as i32).max(self.clip.0)..((cy + r) as i32 + 1).min(self.clip.1) {
            for x in ((cx - r) as i32).max(0)..((cx + r) as i32 + 1).min(self.w as i32) {
                let d = (x as f32 - cx).hypot(y as f32 - cy) / r;
                if d < 1.0 {
                    self.blend(x, y, c, (1.0 - d) * (1.0 - d) * strength);
                }
            }
        }
    }

    /// Disegna lo sprite centrato in cx, appoggiato su `bottom`, largo `width` pixel.
    pub(crate) fn blit(&mut self, mips: &Mips, cx: f32, bottom: f32, width: f32, fog: (u32, f32)) {
        self.blit_fx(mips, cx, bottom, width, fog, SpriteFx::default());
    }

    /// Percorso veloce per sprite senza ritocchi (usato da quasi tutti gli oggetti in LOW).
    #[inline]
    fn blit_plain(&mut self, mips: &Mips, cx: f32, bottom: f32, width: f32, fog: (u32, f32)) {
        if width < 1.0 {
            return;
        }
        let sp = mips.iter().rev().find(|s| s.w as f32 >= width).unwrap_or(&mips[0]);
        let height = width * sp.h as f32 / sp.w as f32;
        let (left, top) = (cx - width * 0.5, bottom - height);
        let (step_x, step_y) = (sp.w as f32 / width, sp.h as f32 / height);
        let fa = (fog.1.clamp(0.0, 1.0) * 256.0) as u32;
        let smooth = width > sp.w as f32;
        for y in (top as i32).max(self.clip.0)..(bottom as i32).min(self.clip.1) {
            let fy = ((y as f32 + 0.5 - top) * step_y - 0.5).max(0.0);
            let row = ((y as f32 + 0.5 - top) * step_y).max(0.0) as usize;
            let line = &sp.px[row.min(sp.h - 1) * sp.w..][..sp.w];
            for x in (left as i32).max(0)..((left + width) as i32).min(self.w as i32) {
                let fx = (x as f32 + 0.5 - left) * step_x;
                let s = if smooth {
                    bilinear(sp, (fx - 0.5).max(0.0), fy)
                } else {
                    line[(fx.max(0.0) as usize).min(sp.w - 1)]
                };
                let a = s >> 24;
                if a == 0 {
                    continue;
                }
                let a = a + (a >> 7);
                let d = &mut self.buf[y as usize * self.w + x as usize];
                let ch = |sh: u32| {
                    let c = (((s >> sh) & 255) * (256 - fa) + ((fog.0 >> sh) & 255) * fa) >> 8;
                    ((c * a + ((*d >> sh) & 255) * (256 - a)) >> 8) << sh
                };
                *d = ch(16) | ch(8) | ch(0);
            }
        }
    }

    /// Variante con rilievo luce/ombra, rollio/pitch e gradazione atmosferica (nessun margine trasparente).
    fn blit_fx(&mut self, mips: &Mips, cx: f32, bottom: f32, width: f32, fog: (u32, f32), fx: SpriteFx) {
        if fx.relief == 0.0 && fx.roll == 0.0 && fx.pitch == 0.0 && fx.jx == 0.0 && fx.jy == 0.0
            && fx.desat == 0.0 && fx.temp == (0, 0, 0)
        {
            self.blit_plain(mips, cx, bottom, width, fog);
            return;
        }
        if width < 1.0 {
            return;
        }
        let sp = mips.iter().rev().find(|s| s.w as f32 >= width).unwrap_or(&mips[0]);
        let mut height = width * sp.h as f32 / sp.w as f32;
        if fx.pitch != 0.0 {
            height *= 1.0 - fx.pitch * 0.04;
        }
        let bottom = bottom + fx.jy + fx.pitch * width * 0.018;
        let (left, top) = (cx - width * 0.5, bottom - height);
        let (step_x, step_y) = (sp.w as f32 / width, sp.h as f32 / height);
        let fa = (fog.1.clamp(0.0, 1.0) * 256.0) as i32;
        let smooth = width > sp.w as f32;
        let relief = fx.relief;
        let dir = self.light_dir();
        let grade_on = fx.desat > 0.002 || fx.temp != (0, 0, 0);
        let ds = (fx.desat * 256.0) as i32;
        let (tr, tg, tb) = fx.temp;
        let (fr, fg, fb) = (((fog.0 >> 16) & 255) as i32, ((fog.0 >> 8) & 255) as i32, (fog.0 & 255) as i32);
        let shear_k = fx.roll * width * 0.065;
        for y in (top as i32).max(self.clip.0)..(bottom as i32).min(self.clip.1) {
            let fy = ((y as f32 + 0.5 - top) * step_y - 0.5).max(0.0);
            let row = ((y as f32 + 0.5 - top) * step_y).max(0.0) as usize;
            let line = &sp.px[row.min(sp.h - 1) * sp.w..][..sp.w];
            let row_t = ((bottom - y as f32 - 0.5) / height).clamp(0.0, 1.0);
            let shear = fx.jx + shear_k * (row_t - 0.35);
            let lit = relief * 38.0 * -dir;
            let lift = relief * 20.0 * (0.5 - row_t);
            for x in (left as i32).max(0)..((left + width) as i32).min(self.w as i32) {
                let sx = (x as f32 + 0.5 - left - shear) * step_x;
                let s = if smooth {
                    bilinear(sp, (sx - 0.5).max(0.0), fy)
                } else {
                    line[(sx.max(0.0) as usize).min(sp.w - 1)]
                };
                let a = s >> 24;
                if a == 0 {
                    continue;
                }
                let a = a + (a >> 7);
                let mut r = ((s >> 16) & 255) as i32;
                let mut g = ((s >> 8) & 255) as i32;
                let mut b = (s & 255) as i32;
                if relief != 0.0 {
                    let side = ((x as f32 - cx) / (width * 0.5)).clamp(-1.0, 1.0);
                    let k = (256.0 + lit * side + lift).max(128.0).min(384.0) as i32;
                    r = (r * k) >> 8;
                    g = (g * k) >> 8;
                    b = (b * k) >> 8;
                }
                if grade_on {
                    let lum = (r * 77 + g * 150 + b * 29) >> 8;
                    r += ((lum - r) * ds >> 8) + tr;
                    g += ((lum - g) * ds >> 8) + tg;
                    b += ((lum - b) * ds >> 8) + tb;
                }
                if fa > 0 {
                    r += (fr - r) * fa >> 8;
                    g += (fg - g) * fa >> 8;
                    b += (fb - b) * fa >> 8;
                }
                let d = &mut self.buf[y as usize * self.w + x as usize];
                let ch = |v: i32, d: u32, sh: u32| ((v.clamp(0, 255) as u32 * a + ((d >> sh) & 255) * (256 - a)) >> 8) << sh;
                *d = ch(r, *d, 16) | ch(g, *d, 8) | ch(b, *d, 0);
            }
        }
    }

    fn sprites(&mut self, r: &Run, v: &View, player: usize) {
        let art = self.art.clone();
        let lv = r.lv();
        // (distanza, offset laterale, elemento)
        let mut items: Vec<(f32, f32, Item)> = Vec::new();
        let road = lv.width;
        let step = lv.step();
        let first = (r.pos / step) as i32;
        for i in first..first + (260.0 / step) as i32 {
            for (slot, prop) in lv.props(i).into_iter().enumerate() {
                // variante e taglia cambiano da un esemplare all'altro (stesso punto, stessa pianta)
                let n = sprites::hash(i * 7 + slot as i32, lv.seed as i32) as usize;
                let grown = 0.9 + (n / 16 % 21) as f32 * 0.01;
                let (mips, scale) = match prop.kind {
                    Kind::Palm(v) => (&art.palms[v][n % 3], grown),
                    Kind::Pine(v) => (&art.pines[v][n % 3], grown),
                    Kind::Tree(v) => (&art.trees[v][n % 3], grown),
                    Kind::Cactus => (&art.cactus[n % 4], grown),
                    Kind::Rock(v) => (&art.rocks[v][n % 3], 1.0),
                    Kind::Container(v) => (&art.containers[v], 1.0),
                    Kind::Crane => (&art.crane, 1.0),
                    Kind::Lamp(v) => (&art.lamps[v], 1.0),
                    Kind::Board(v) => (&art.boards[v], 1.0),
                    Kind::House(v) => (&art.houses[v], 1.0),
                };
                items.push((i as f32 * step - r.pos, prop.x, Item::Scenery(mips, prop.width * scale)));
            }
        }
        // guardrail continui
        let (rl, rr) = lv.rails;
        let sides: &[f32] = match (rl, rr) {
            (true, true) => &[-1.0, 1.0],
            (false, true) => &[1.0],
            _ => &[],
        };
        let first = (r.pos / 4.0) as i32 + 1;
        for i in first..first + 45 {
            let z = i as f32 * 4.0 - r.pos;
            for side in sides {
                items.push((z, side * (road + RAIL_OFFSET), Item::Rail(z + 4.0)));
            }
        }
        for c in &r.cars {
            items.push((c.s - r.pos, c.x, Item::Car(c.color)));
        }
        items.push((PLAYER_Z, r.x, Item::Player));
        let key = |i: &(f32, f32, Item)| match i.2 {
            Item::Rail(_) => i.0.max(PLAYER_Z + 0.1),
            _ => i.0,
        };
        items.sort_by(|a, b| key(b).total_cmp(&key(a)));
        for (z, x, item) in items {
            // oltre il dosso non si vede
            if !(4.0..=240.0).contains(&z) || (v.k < 0.0 && z > (CAM_H / -v.k).sqrt() * 1.15) {
                continue;
            }
            let (sx, sy, s) = v.project(z, x);
            let tint = lv.tint(z);
            let air = lv.air(z);
            let dist_t = ((z - 40.0) / 190.0).clamp(0.0, 1.0);
            let extra_fog = if self.ultra { 0.20 } else if self.fx { 0.10 } else { 0.0 };
            let fog = (
                mix(tint.0, air.fog, if self.fx { 0.60 } else { 0.35 }),
                (tint.1.max(air.haze) + extra_fog * dist_t).min(0.88),
            );
            let grade = if self.fx { (air.desat, air.temp) } else { (0.0, (0, 0, 0)) };
            match item {
                Item::Scenery(m, width) => {
                    let is_house = art.houses.iter().any(|h| std::ptr::eq(m, h));
                    let is_rock = art.rocks.iter().flatten().any(|rk| std::ptr::eq(m, rk));
                    let px = width * s;
                    // nessun sink: la base dello sprite coincide con il piano di proiezione
                    let base_y = sy;
                    let sp = m.iter().rev().find(|s| s.w as f32 >= px).unwrap_or(&m[0]);
                    let height_px = px * sp.h as f32 / sp.w as f32;
                    self.cast_shadow(v, lv, z, x, sx, s, sy, px, height_px, is_house || is_rock);

                    // micro-contrasto luce/ombra su capanne, rocce e palazzi senza margini trasparenti
                    let relief = if is_house || is_rock { if self.fx { 0.95 } else { 0.45 } } else { 0.0 };
                    self.blit_fx(m, sx, base_y, px, fog, SpriteFx { relief, desat: grade.0, temp: grade.1, ..SpriteFx::default() });

                    // di sera, di notte e col temporale i lampioni fanno luce
                    if matches!(lv.mood, Mood::Night | Mood::Dusk | Mood::Storm) && z < 150.0 {
                        let fade = 1.0 - z / 150.0;
                        for (lamp, side) in art.lamps.iter().zip([1.0, -1.0]) {
                            if std::ptr::eq(m, lamp) {
                                let (lx, ly) = (sx + side * 0.367 * px, base_y - 1.95 * px);
                                self.glow(lx, ly, 0.5 * px, 0xFFD878, 0.8 * fade);
                                if self.ultra && z < 95.0 {
                                    let pool_x = sx - side * 0.35 * px + self.light_dir() * 0.18 * px;
                                    self.glow(pool_x, base_y + 1.0, 0.72 * px, 0xFFC868, 0.24 * fade);
                                }
                            }
                        }
                    }
                }
                Item::Car(color) => {
                    if let Some((_, m)) = art.traffic.iter().find(|t| t.0 == color) {
                        if is_wet(lv) && z < 70.0 && (self.ultra || self.fx) {
                            self.reflection(sx, sy, s, if self.ultra { 0.5 } else { 0.28 });
                        }
                        let sp = m.iter().rev().find(|sp| sp.w as f32 >= PLAYER_W * s).unwrap_or(&m[0]);
                        let height_px = PLAYER_W * s * sp.h as f32 / sp.w as f32;
                        self.cast_shadow(v, lv, z, x, sx, s, sy, PLAYER_W * s, height_px, false);
                        self.blit_fx(m, sx, sy, PLAYER_W * s, fog, SpriteFx { relief: if self.fx { 0.28 } else { 0.0 }, desat: grade.0, temp: grade.1, ..SpriteFx::default() });
                        // fanali posteriori delle auto rivali, coerenti con l'ora
                        if matches!(lv.mood, Mood::Night | Mood::Dusk | Mood::Sunset | Mood::Storm) && z < 65.0 {
                            let fade = (1.0 - z / 65.0) * 0.55;
                            let width = PLAYER_W * s;
                            let ly = sy - width * 0.253;
                            for side in [-0.29, 0.29] {
                                let lx = sx + side * width;
                                if self.fx {
                                    self.glow(lx, ly, width * 0.10, 0xFF2010, fade);
                                } else if z < 40.0 {
                                    self.rect(lx as i32 - 1, ly as i32, 2, 2, 0xA81810);
                                }
                            }
                        }
                    }
                }
                Item::Rail(end) => {
                    let (ex, ey, es) = v.project(end, x);
                    let (steel, light) = (mix(0x8C949C, fog.0, fog.1), mix(0xF0F4F8, fog.0, fog.1));
                    self.rect(sx as i32, (sy - 0.7 * s) as i32, (0.12 * s).max(1.0) as i32, (0.7 * s) as i32, mix(steel, 0, 0.35));
                    let n = (ex - sx).abs().max(1.0).min(self.w as f32) as i32;
                    for c in 0..=n {
                        let t = c as f32 / n as f32;
                        let (px, py, ps) = (sx + (ex - sx) * t, sy + (ey - sy) * t, s + (es - s) * t);
                        let top = (py - 0.8 * ps) as i32;
                        self.rect(px as i32, top, 1, (0.32 * ps).max(1.0) as i32, steel);
                        self.rect(px as i32, top, 1, (0.08 * ps).max(1.0) as i32, light);
                        if self.ultra {
                            self.rect(px as i32, (py - 0.64 * ps) as i32, 1, (0.035 * ps).max(1.0) as i32, mix(steel, 0, 0.45));
                            self.blend(px as i32, py as i32, 0x000000, 0.35);
                            self.blend(px as i32, py as i32 + 1, 0x000000, 0.2);
                        }
                    }
                }
                Item::Player => {
                    let offroad = r.x.abs() > lv.width && r.speed > 10.0;
                    let rough = r.x.abs() > lv.width;
                    let curb = r.x.abs() > lv.width - 0.25;
                    let sf = (r.speed / 80.0).clamp(0.0, 1.0);
                    // tremore solo su cordoli e fuori-strada, asfalto stabile
                    let shake = if curb && r.speed > 5.0 { ((r.total * 40.0) as i32 & 1) as f32 * if rough { 2.0 } else { 1.0 } } else { 0.0 };
                    let amp = (0.25 + 0.75 * sf) * if offroad { 2.0 } else if curb { 0.6 } else { 0.05 };
                    let jx = r.vibe.sin() * amp * s * 0.10;
                    let jy = (r.vibe * 1.9).cos() * amp * s * 0.06 + shake;
                    let (px, py) = (sx + jx, sy + jy);
                    let width = PLAYER_W * s;
                    let (soft, col) = self.ground_surface(lv, r.x);
                    let elev = self.sun_elev(lv);
                    let dir = self.light_dir();
                    // ombra proiettata morbida, allineata a light_dir() (niente linea rigida di contatto)
                    let stretch = 0.35 + (1.0 - elev) * 1.3;
                    if self.fx {
                        let (gx, gy, _) = v.project((PLAYER_Z - 1.25 * (1.0 - elev) * 0.35).max(3.0), r.x + dir * 1.25 * stretch * 0.55);
                        let rx = width * (0.66 + 0.20 * (1.0 - elev)) * (1.0 + 0.22 * soft);
                        let ry = width * (0.10 + 0.12 * soft) + (gy - sy).abs() * 0.6;
                        self.shadow_soft(gx, gy, rx, ry, 0.62 - 0.18 * soft, soft.max(0.25), col);
                    } else {
                        // LOW: ellisse compatta di poche righe, senza riproiezione sul dosso
                        let cx = sx + dir * width * 0.30 * stretch;
                        self.shadow_soft(cx, sy + 0.5, width * 0.56, 1.8, 0.42 - 0.10 * soft, 0.55, col);
                    }
                    if (r.steer != 0.0 && r.speed > 45.0) || offroad || r.bump > 0.4 || (r.braking && r.speed > 40.0) {
                        let col = if offroad { mix(lv.pal.ground, 0xFFFFFF, 0.3) } else { 0xD8D8E0 };
                        // molte particelle piccole e tenui invece di pochi globi
                        let (count, size, alpha) = if self.fx { (34, 0.85, 0.85) } else { (12, 1.0, 0.8) };
                        for k in 0..count {
                            let age = (r.total * 2.2 + k as f32 * 0.618).fract();
                            let side = if k % 2 == 0 { -0.8 } else { 0.8 };
                            let jitter = ((k * 7) % 11) as f32 * 0.045 - 0.22;
                            let qx = px + (side - r.steer * age * 1.3 + jitter * (0.4 + age)) * s;
                            let qy = py - (age * 0.5 + jitter.abs() * age) * s;
                            self.glow(qx, qy, (0.08 + age * 0.3) * s * size, col, (1.0 - age) * alpha);
                        }
                    }
                    if self.ultra && is_wet(lv) {
                        self.reflection(px, py, s, 0.5 + r.brake_glow * 0.5);
                    }
                    self.slipstream(px, py, s, r);
                    // l'auto del giocatore resta leggibile anche di notte
                    self.blit_fx(&art.players[player][(r.steer as i32 + 1) as usize], px, py, width,
                        (fog.0, fog.1 * 0.45),
                        SpriteFx { relief: if self.fx { 0.35 } else { 0.0 }, roll: r.roll, pitch: r.pitch, ..SpriteFx::default() });
                    // schizzi d'acqua o polvere sollevati dalle ruote
                    let spray = is_wet(lv) && r.speed > 25.0;
                    if self.ultra && (spray || offroad) {
                        let col = if offroad { mix(lv.pal.ground, 0xFFFFFF, 0.45) } else { 0xE8F4FF };
                        for k in 0..70 {
                            let age = (r.total * 3.1 + k as f32 * 0.618).fract();
                            let side = if k % 2 == 0 { -0.78 } else { 0.78 };
                            let spread = ((k * 13) % 17) as f32 / 17.0 - 0.5;
                            let qx = px + (side + spread * age * 1.1 - r.steer * age * 0.6) * s;
                            let qy = py - (age * (1.0 - age) * (1.2 + spread.abs() * 2.2)) * s;
                            // goccia sfumata, piu' grande mentre si disperde
                            self.glow(qx, qy, (0.03 + age * 0.045) * s, col, (1.0 - age * age) * 1.1);
                        }
                    }
                    // fanali posteriori: accensione immediata in frenata, bagliore calibrato
                    let bg = r.brake_glow;
                    let ly = py - width * 0.253;
                    for side in [-0.29, 0.29] {
                        let lx = px + side * width;
                        if self.fx || bg > 0.04 {
                            self.glow(lx, ly, width * (0.075 + 0.115 * bg), mix(0xC01008, 0xFF2410, bg), 0.30 + 0.90 * bg);
                            if bg > 0.20 {
                                self.glow(lx, ly, width * (0.03 + 0.04 * bg), 0xFFF0C0, bg);
                            }
                        } else {
                            self.rect(lx as i32 - 2, ly as i32 - 1, 5, 3, 0xB01810);
                        }
                    }
                    // riflesso dei freni sull'asfalto bagnato o di notte
                    if bg > 0.08 {
                        let spill = if is_wet(lv) { 0.55 } else if matches!(lv.mood, Mood::Night | Mood::Dusk | Mood::Storm) { 0.30 } else { 0.12 };
                        for side in [-0.29, 0.29] {
                            let lx = px + side * width + dir * width * 0.06;
                            if self.fx {
                                self.glow(lx, sy + width * 0.10, width * (0.14 + 0.10 * bg), 0xFF2818, bg * spill);
                            } else if width > 30.0 {
                                self.blend(lx as i32, sy as i32 + 2, 0xFF2414, bg * spill * 0.6);
                            }
                        }
                    }
                    if self.ultra && matches!(lv.mood, Mood::Night | Mood::Dusk | Mood::Sunset | Mood::Storm) {
                        let speed_boost = (r.speed / 120.0).clamp(0.0, 1.0) * 0.14;
                        for side in [-0.29, 0.29] {
                            let lx = px + side * width;
                            let radius = width * if bg > 0.5 { 0.27 } else { 0.20 + speed_boost * 0.4 };
                            let c = if bg > 0.5 { 0xFF3820 } else { 0xB81810 };
                            let a = if bg > 0.5 { 0.46 } else { 0.14 + speed_boost };
                            self.glow(lx, sy + width * 0.05, radius, c, a);
                        }
                    }
                    if r.sparks > 0.0 {
                        let cx = sx + r.spark_side * 0.95 * s;
                        self.glow(cx, sy - 0.35 * s, 0.35 * s, 0xFFC040, 0.9);
                        for k in 0..18 {
                            let t = (r.total * 3.0 + k as f32 * 0.173).fract();
                            let up = (k % 6) as f32 * 0.12;
                            let qx = cx + r.spark_side * t * (0.3 + (k % 4) as f32 * 0.2) * s;
                            let qy = sy - (0.3 + up * t * 2.0 - t * t * 0.7) * s;
                            self.rect(qx as i32, qy as i32, if self.ultra { 5 } else { 3 }, if self.ultra { 3 } else { 2 }, if k % 3 == 0 { 0xFFFFFF } else { 0xFFD030 });
                        }
                    }
                }
            }
        }
    }

    /// Pioggia nella tempesta, neve sulla costa ghiacciata.
    fn weather(&mut self, r: &Run, y0: i32, h: i32) {
        let rain = r.lv().mood == Mood::Storm;
        if !rain && r.lv().theme != Theme::Snow {
            return;
        }
        let w = self.w as i32;
        for i in 0..w / 4 {
            let n = sprites::hash(i, 77) as i32;
            let speed = if rain { 420.0 } else { 45.0 } + (n % 40) as f32;
            let y = y0 + ((r.total * speed) as i32 + n / 7 % h) % h;
            let x = (n % w + if rain { -(y / 4) } else { ((r.total * 2.0 + i as f32).sin() * 8.0) as i32 }).rem_euclid(w);
            if rain {
                for d in 0..if self.ultra { 12 } else { 7 } {
                    self.blend(x - d / 3, y + d, 0xC8E0FF, 0.45);
                }
            } else {
                self.rect(x, y, 1 + n % 2, 1 + n % 2, 0xFFFFFF);
            }
        }
    }

    /// Griglia 10 settori x 5 tappe. `status`: 0 bloccata, 1 sbloccata, 2 completata.
    pub fn level_grid(&mut self, status: &[u8], selected: usize) {
        self.clip = (0, self.h as i32);
        let (w, h) = (self.w as i32, self.h as i32);
        let k = text_scale(w);
        self.shade(0, 0, w, h, 0.65);
        self.centered(3 * k, "WORLD TOUR - LIVELLI", k, 0xFF9030);
        let (row, col) = (9 * k, 34 * k);
        let (left, top) = ((w - col * 5) / 2 + 12 * k, 15 * k);
        for (i, &st) in status.iter().enumerate() {
            let (x, y) = (left + (i % 5) as i32 * col, top + (i / 5) as i32 * row);
            if i % 5 == 0 {
                self.text(x - 30 * k, y, &format!("S{:02}", i / 5 + 1), k, 0x90A0B0);
            }
            if i == selected {
                self.rect(x - 3 * k, y - k, 24 * k, 9 * k, 0xC02860);
            }
            let (mark, color) = match st {
                2 => ("*", 0x40E060),
                1 => ("", 0xFFE040),
                _ => ("-", 0x606878),
            };
            self.text(x, y, &format!("{:02}{}", i + 1, mark), k, color);
        }
        let lv = &LEVELS[selected];
        let state = ["BLOCCATO", "SBLOCCATO", "COMPLETATO"][status[selected] as usize];
        self.centered(h - 20 * k, lv.name, k, 0xFFFFFF);
        self.centered(h - 11 * k, &format!("STAGE {}/{} - {}", lv.id, COUNT, state), k, 0x80C8FF);
    }

    fn apply_vignette(&mut self) {
        let y0 = self.clip.0.clamp(0, self.h as i32) as usize;
        let y1 = self.clip.1.clamp(0, self.h as i32) as usize;
        let (a, b) = (y0 * self.w, y1 * self.w);
        for (px, &k) in self.buf[a..b].iter_mut().zip(&self.vignette[a..b]) {
            let k = k as u32;
            *px = ((((*px & 0xFF00FF) * k) >> 8) & 0xFF00FF) | ((((*px & 0x00FF00) * k) >> 8) & 0x00FF00);
        }
    }

    /// Scie rosse tremolanti sotto i fanali, sull'asfalto bagnato.
    fn reflection(&mut self, sx: f32, sy: f32, s: f32, strength: f32) {
        let length = (1.25 * s) as i32;
        let half = (0.16 * s).max(1.0) as i32;
        for side in [-0.67, 0.67] {
            for dy in 0..length {
                let t = dy as f32 / length.max(1) as f32;
                let wobble = ((dy as f32 * 0.37 + side * 3.1).sin() * t * half as f32 * 1.15) as i32;
                let ripple = 0.55 + 0.45 * ((dy as f32 * 0.9).sin().abs());
                let spread = half + ((t * 2.5) as i32);
                for dx in -spread..=spread {
                    let edge = 1.0 - (dx.abs() as f32 / (spread + 1) as f32);
                    let a = (1.0 - t).powf(1.35) * edge * ripple * strength * 0.72;
                    let col = if t < 0.35 { 0xFF4528 } else { 0xC82418 };
                    self.blend((sx + side * s) as i32 + dx + wobble, sy as i32 + dy, col, a);
                }
            }
        }
    }

    /// Ombra ellittica con morbidezza e tinta regolabili (asfalto netto, neve/sabbia diffusa).
    fn shadow_soft(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, strength: f32, soft: f32, col: u32) {
        if rx < 1.2 {
            return;
        }
        let ry = ry.max(1.0);
        let s = soft.clamp(0.0, 1.0);
        for y in ((cy - ry) as i32).max(self.clip.0)..((cy + ry) as i32 + 1).min(self.clip.1) {
            let dy = (y as f32 - cy) / ry;
            let dy2 = dy * dy;
            for x in ((cx - rx) as i32).max(0)..((cx + rx) as i32 + 1).min(self.w as i32) {
                let dx = (x as f32 - cx) / rx;
                let d = dx * dx + dy2;
                if d < 1.0 {
                    let u = 1.0 - d;
                    self.blend(x, y, col, u * (s + (1.0 - s) * u) * strength);
                }
            }
        }
    }

    /// Contatto ancorato alla base reale: riga netta su asfalto, sfumata su neve/sabbia/erba.
    fn contact(&mut self, cx: f32, cy: f32, rx: f32, strength: f32, soft: f32, col: u32) {
        if rx < 1.0 {
            return;
        }
        let y = cy as i32;
        if y < self.clip.0 || y >= self.clip.1 {
            return;
        }
        let inv = 1.0 / rx;
        let spread = soft > 0.4;
        for x in ((cx - rx) as i32).max(0)..((cx + rx) as i32 + 1).min(self.w as i32) {
            let t = (x as f32 - cx) * inv;
            let u = 1.0 - t * t;
            if u > 0.0 {
                let a = u * strength;
                self.blend(x, y, col, a * (1.0 - 0.35 * soft));
                if spread {
                    // due righe deboli: alone diffuso senza spostare la base
                    let halo = a * 0.26 * soft;
                    if y - 1 >= self.clip.0 {
                        self.blend(x, y - 1, col, halo);
                    }
                    if y + 1 < self.clip.1 {
                        self.blend(x, y + 1, col, halo);
                    }
                }
            }
        }
    }

    /// Direzione delle ombre (-1..1), opposta al sole.
    fn light_dir(&self) -> f32 {
        ((self.w as f32 * 0.5 - self.sun_x) / (self.w as f32 * 0.5)).clamp(-1.0, 1.0)
    }

    /// Altezza normalizzata del sole (coerente con `background`): bassa all'alba/tramonto, alta a mezzogiorno.
    fn sun_elev(&self, lv: &Level) -> f32 {
        let high = match lv.mood {
            Mood::Dawn => 20.0,
            Mood::Morning => 48.0,
            Mood::Noon => 78.0,
            Mood::Sunset => 22.0,
            Mood::Dusk | Mood::Storm => 9.0,
            Mood::Night => 66.0,
            Mood::Day | Mood::Fog => 55.0,
        };
        high / 80.0
    }

    /// Morbidezza e tinta dell'ombra in base alla superficie sotto l'oggetto.
    fn ground_surface(&self, lv: &Level, x: f32) -> (f32, u32) {
        let off = x.abs() > lv.width;
        let soft = if lv.theme == Theme::Snow {
            0.80
        } else if is_wet(lv) {
            if off { 0.55 } else { 0.06 }
        } else if off {
            match lv.theme {
                Theme::Beach | Theme::Desert => 0.72,
                Theme::Cliffs | Theme::Storm | Theme::Canyon => 0.60,
                _ => 0.62,
            }
        } else {
            0.08
        };
        let col = if lv.theme == Theme::Snow {
            0x2C3C52
        } else if off && matches!(lv.theme, Theme::Beach | Theme::Desert) {
            0x34281A
        } else if off {
            0x10180E
        } else {
            0x080810
        };
        (soft, col)
    }

    /// Ombra di contatto + proiezione sul terreno reale (dossi e pendenze), scalata per distanza.
    fn cast_shadow(&mut self, v: &View, lv: &Level, z: f32, x: f32, sx: f32, s: f32, sy: f32,
                   width_px: f32, height_px: f32, ground_hug: bool) {
        let cutoff = if self.fx { 120.0 } else { 70.0 };
        let fade = (1.0 - z / cutoff).clamp(0.0, 1.0);
        if fade <= 0.0 {
            return;
        }
        let (soft, col) = self.ground_surface(lv, x);
        let elev = self.sun_elev(lv);
        let stretch = 0.35 + (1.0 - elev) * 1.25;
        let dir = self.light_dir();
        let rx = width_px * (if ground_hug { 0.46 } else { 0.36 }) * (1.0 + (1.0 - elev) * 0.28);
        // nucleo di contatto sempre sulla base, senza drop_y
        self.contact(sx, sy, rx * (if ground_hug { 0.95 } else { 0.80 }),
            (fade * (0.48 + 0.16 * (1.0 - soft))).min(1.0), soft, col);
        if !self.fx {
            return;
        }
        // la punta dell'ombra cade sul piano inclinato: si riproietta a z diverso
        let height_m = height_px / s.max(1.0);
        let (gx, gy, _) = v.project((z - height_m * (1.0 - elev) * 0.28).max(3.0), x + dir * height_m * stretch * 0.55);
        let ry = (rx * (0.14 + 0.18 * soft) + (gy - sy).abs() * 0.65).max(1.2);
        self.shadow_soft(gx, gy, rx * 1.22, ry, fade * (0.36 + 0.20 * (1.0 - soft)), soft, col);
    }

    /// Finitura per riga: nebbia/desaturazione/temperatura per tema e raccordo asfalto-ciglio-banchina.
    fn surface_finish(&mut self, r: &Run, v: &View, y0: i32, h: i32) {
        let lv = r.lv();
        let hw = lv.width;
        let w = self.w;
        for y in (y0 + h / 4).max(self.clip.0)..(y0 + h).min(self.clip.1) {
            let Some(z) = v.depth(y as f32 + 0.5) else { continue };
            if z > 340.0 {
                continue;
            }
            let (cx, _, s) = v.project(z, 0.0);
            let air = lv.air(z);
            // LOW: solo tinta di nebbia oltre 30 m (presso l'auto e' quasi azzerata)
            let fa = if !self.fx && z < 30.0 { 0 } else { (air.haze * 256.0) as i32 };
            // LOW: nessuna desaturazione per-pixel (contributo a costo nullo)
            let ds = if self.fx { (air.desat * 256.0) as i32 } else { 0 };
            let (tr, tg, tb) = air.temp;
            let (fr, fg, fb) = (
                (((air.fog >> 16) & 255) as i32 + tr).clamp(0, 255),
                (((air.fog >> 8) & 255) as i32 + tg).clamp(0, 255),
                ((air.fog & 255) as i32 + tb).clamp(0, 255),
            );
            let (b1, b2) = (hw * s, hw * 1.16 * s);
            let base = y as usize * w;
            let mut prev = self.buf[base];
            for x in 0..w {
                let cur = self.buf[base + x];
                let next = self.buf[base + (x + 1).min(w - 1)];
                let mut rr = ((cur >> 16) & 255) as i32;
                let mut gg = ((cur >> 8) & 255) as i32;
                let mut bb = (cur & 255) as i32;
                // ammorbidisce solo le strette fasce dei bordi (nessun blur globale)
                let d = (x as f32 - cx).abs();
                let edge = (d - b1).abs().min((d - b2).abs());
                if edge < 2.2 {
                    let k = ((2.2 - edge) * 92.0) as i32;
                    rr += ((((((prev >> 16) & 255) + ((next >> 16) & 255)) >> 1) as i32) - rr) * k >> 8;
                    gg += ((((((prev >> 8) & 255) + ((next >> 8) & 255)) >> 1) as i32) - gg) * k >> 8;
                    bb += (((((prev & 255) + (next & 255)) >> 1) as i32 - bb) * k) >> 8;
                }
                if ds > 0 {
                    let lum = (rr * 77 + gg * 150 + bb * 29) >> 8;
                    rr += (lum - rr) * ds >> 8;
                    gg += (lum - gg) * ds >> 8;
                    bb += (lum - bb) * ds >> 8;
                }
                if fa > 0 {
                    rr += (fr - rr) * fa >> 8;
                    gg += (fg - gg) * fa >> 8;
                    bb += (fb - bb) * fa >> 8;
                }
                self.buf[base + x] = (rr.clamp(0, 255) as u32) << 16 | (gg.clamp(0, 255) as u32) << 8 | bb.clamp(0, 255) as u32;
                prev = cur;
            }
        }
    }

    /// Scia luminosa coerente con lo slipstream e il turbo.
    fn slipstream(&mut self, sx: f32, sy: f32, s: f32, r: &Run) {
        let g = r.slip_glow;
        if g < 0.03 || r.speed < 20.0 {
            return;
        }
        let w = PLAYER_W * s;
        let power = g * (r.speed / 70.0).clamp(0.2, 1.2);
        let n = if self.ultra { 14 } else if self.fx { 8 } else { 3 };
        for k in 0..n {
            let t = (r.total * (2.4 + k as f32 * 0.15) + k as f32 * 0.618).fract();
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let spread = side * (0.42 + t * 0.45 + ((k * 7) % 5) as f32 * 0.03) * w;
            let px = sx + spread + (r.vibe + k as f32).sin() * w * 0.03 * t;
            let py = sy + (t * (if self.fx { 1.5 } else { 0.55 }) - 0.12) * w;
            let col = if r.boost > 0.0 { mix(0x30E0FF, 0xFF40C0, t) } else { 0x50D8FF };
            let a = (1.0 - t) * power * (if self.fx { 0.42 } else { 0.35 });
            if self.fx {
                self.glow(px, py, (0.035 + t * 0.08) * w, col, a);
            } else {
                self.blend(px as i32, py as i32, col, a);
                self.blend(px as i32, py as i32 + 1, col, a * 0.5);
            }
        }
    }

    fn text(&mut self, x: i32, y: i32, s: &str, k: i32, c: u32) {
        for (pass, off) in [(0, k), (1, 0)] {
            for (i, ch) in s.chars().enumerate() {
                for (row, bits) in glyph(ch).iter().enumerate() {
                    for col in 0..5 {
                        if bits & (16 >> col) != 0 {
                            let color = if pass == 0 { 0x101028 } else { mix(0xFFFFFF, c, row as f32 / 4.0) };
                            self.rect(x + off + (i as i32 * 6 + col) * k, y + off + row as i32 * k, k, k, color);
                        }
                    }
                }
            }
        }
    }

    fn centered(&mut self, y: i32, s: &str, k: i32, c: u32) {
        let x = (self.w as i32 - s.len() as i32 * 6 * k) / 2;
        self.text(x, y, s, k, c);
    }

    fn hud(&mut self, r: &Run, y0: i32, y1: i32) {
        let w = self.w as i32;
        let k = text_scale(w);
        let lv = r.lv();
        self.text(5, y0 + 4, &format!("SCORE {:07}", r.score as u64), k, 0x80C8FF);
        self.text(5, y0 + 6 + 8 * k, lv.name, k, 0xFFC020);
        self.text(5, y0 + 8 + 16 * k, &format!("STAGE {}/{}", lv.id, COUNT), k, 0xFFFFFF);
        self.centered(y0 + 3, "TIME", k, 0xFFFFFF);
        self.centered(y0 + 4 + 8 * k, &format!("{:02}", r.time.ceil() as u32), k + 2, if r.time < 10.0 { 0xFF2020 } else { 0xFFB000 });
        if r.popup > 0.0 && !r.over {
            let secs = if r.popup_secs.fract().abs() < 0.05 { format!("-{:.0}s", r.popup_secs) } else { format!("-{:.1}s", r.popup_secs) };
            self.centered(y0 + 7 + 8 * k + 7 * (k + 2), &secs, k + 1, 0xFF2020);
        }
        let total = format!("TOTAL {}:{:04.1}", r.total as u32 / 60, r.total % 60.0);
        self.text(w - total.len() as i32 * 6 * k - 4, y0 + 4, &total, k, 0x80C8FF);
        let speed = format!("GEAR {} {:3} KMH", r.gear + 1, (r.speed * 3.6) as u32);
        self.text(w - speed.len() as i32 * 6 * k - 4, y1 - 9 * k, &speed, k, 0xFFC020);

        self.text(5, y1 - 17 * k, if r.boost > 0.0 { "TURBO" } else { "SLIPSTREAM" }, k, 0x40D0FF);
        let fill = if r.boost > 0.0 { r.boost / 2.5 } else { r.slip };
        let (len, top) = (60 * k, y1 - 8 * k);
        self.rect(4, top - 1, len + 2, 5 * k + 2, 0xF0F0F0);
        self.rect(5, top, len, 5 * k, 0x182030);
        for i in 0..(len as f32 * fill.clamp(0.0, 1.0)) as i32 {
            let c = mix(0x20E0FF, 0xFF30C0, i as f32 / len as f32);
            self.rect(5 + i, top, 1, 5 * k, c);
            self.rect(5 + i, top, 1, k, mix(c, 0xFFFFFF, 0.55));
        }

        let mid = y0 + (y1 - y0) / 4 + 14 * k;
        if r.over {
            // disegnato per ultimo: niente della scena puo' attraversarlo
            let top = y0 + (y1 - y0) / 2 - 18 * k;
            self.shade(0, top, w, 44 * k, 0.75);
            self.rect(0, top, w, k, 0xFF3060);
            self.rect(0, top + 43 * k, w, k, 0xFF3060);
            self.centered(top + 6 * k, if r.won { "GOAL" } else { "GAME OVER" }, k * 3, 0xFF4040);
            self.centered(top + 32 * k, "R - RICOMINCIA   ESC - MENU", k, 0x80C8FF);
        } else if r.banner > 0.0 {
            let top = mid - 8 * k;
            self.shade(0, top, w, 30 * k, 0.7);
            self.centered(top + 4 * k, &format!("SETTORE {} COMPLETATO", lv.sector - 1), k * 2, 0x40FF80);
            self.centered(top + 21 * k, &format!("AVANTI: SETTORE {}", lv.sector), k, 0xFFFFFF);
        } else if r.level + 1 < COUNT && lv.length - r.pos < 450.0 {
            self.centered(mid, &format!("PROSSIMA: {}", LEVELS[r.level + 1].name), k, 0xFFE020);
        } else if lv.length - r.pos < 450.0 {
            self.centered(mid, "TRAGUARDO FINALE", k * 2, 0xFFE020);
        } else if r.msg > 0.0 {
            self.centered(mid, &format!("SETTORE {} - {}", lv.sector, lv.name), k, 0xFFB000);
        }
    }

    fn shade(&mut self, x: i32, y: i32, w: i32, h: i32, a: f32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.blend(xx, yy, 0x080818, a);
            }
        }
    }

    /// Titolo e voci sopra la scena animata.
    pub fn menu(&mut self, entries: &[String], selected: usize) {
        self.clip = (0, self.h as i32);
        let (w, h) = (self.w as i32, self.h as i32);
        let k = text_scale(w);
        let big = w * 8 / 10 / 66;
        self.shade(0, h / 20, w, big * 7 + 8 * k, 0.55);
        self.centered(h / 20 + 4 * k, "COAST DRIVE", big, 0xFF8020);
        let top = h / 20 + big * 7 + 14 * k;
        let max_len = entries.iter().map(|e| e.chars().count()).max().unwrap_or(16) as i32;
        let width = (max_len + 6) * 6 * k;
        self.shade((w - width) / 2, top, width, entries.len() as i32 * 10 * k + 6 * k, 0.65);
        for (i, e) in entries.iter().enumerate() {
            let y = top + 5 * k + i as i32 * 10 * k;
            if i == selected {
                self.rect((w - width) / 2 + k, y - 2 * k, width - 2 * k, 11 * k, 0xC02860);
            }
            self.centered(y, e, k, if i == selected { 0xFFF080 } else { 0x90C8FF });
        }
        self.centered(h - 10 * k, "FRECCE - SCEGLI  INVIO - OK", k, 0xFFFFFF);
        const CREDIT: &str = "SVILUPPATO CON IA - WWW.ANDREALINUX.IT";
        let ck = 1;
        let cw = CREDIT.chars().count() as i32 * 6 * ck;
        let ch = 5 * ck;
        let cx = (w - cw - 6).max(4);
        let cy = (h - ch - 4).max(4);
        self.shade(cx - 2, cy - 1, cw + 4, ch + 2, 0.55);
        self.text(cx, cy, CREDIT, ck, 0xB8C4D4);
    }

    pub fn draw(&mut self, r: &Run, y0: i32, h: i32, player: usize, hud: bool) {
        self.clip = (y0, y0 + h);
        let mut v = View::new(self.w, y0, h, r.lv(), r.pos, r.x);
        if r.shake > 0.0 && !r.over {
            v.horizon += (r.total * 90.0).sin() * r.shake * h as f32 * 0.03;
        }
        self.background(r, &v, y0);
        if r.lv().mood == Mood::Fog {
            self.mist(&v, y0, r.lv().pal.sky_low);
        }
        self.road(r, &v, y0 + h / 4, y0 + h);
        self.surface_finish(r, &v, y0, h);
        if self.fx {
            self.atmosphere(r, &v, y0, h);
        }
        if self.ultra {
            let hy = v.horizon as i32;
            let tint = r.lv().pal.sky_low;
            let w = self.w as i32;
            for dy in -6i32..=6 {
                let fall = 1.0 - (dy.abs() as f32 / 7.0);
                for x in (0..w).step_by(2) {
                    self.blend(x, hy + dy, tint, fall * 0.14);
                }
            }
            if matches!(r.lv().mood, Mood::Sunset | Mood::Dusk) || r.lv().theme == Theme::Beach {
                self.glow(self.sun_x, v.horizon + 4.0, self.w as f32 * 0.14, 0xFFD090, 0.12);
            }
        }
        self.sprites(r, &v, player);
        self.weather(r, y0, h);
        if self.fx {
            self.apply_vignette();
        }
        if hud {
            self.hud(r, y0, y0 + h);
        }
    }

    pub fn pause(&mut self) {
        self.clip = (0, self.h as i32);
        self.centered(self.h as i32 / 2, "PAUSA", 4, 0xFFC020);
    }
}

fn bilinear(sp: &sprites::Sprite, x: f32, y: f32) -> u32 {
    let (ix, iy) = ((x as usize).min(sp.w - 1), (y as usize).min(sp.h - 1));
    let (jx, jy) = ((ix + 1).min(sp.w - 1), (iy + 1).min(sp.h - 1));
    let (tx, ty) = ((x.fract() * 16.0) as u32, (y.fract() * 16.0) as u32);
    let q = [
        (sp.px[iy * sp.w + ix], (16 - tx) * (16 - ty)),
        (sp.px[iy * sp.w + jx], tx * (16 - ty)),
        (sp.px[jy * sp.w + ix], (16 - tx) * ty),
        (sp.px[jy * sp.w + jx], tx * ty),
    ];
    let a: u32 = q.iter().map(|(p, w)| (p >> 24) * w).sum();
    if a == 0 {
        return 0;
    }
    let c = |sh: u32| (q.iter().map(|(p, w)| ((p >> sh) & 255) * (p >> 24) * w).sum::<u32>() / a) << sh;
    ((a >> 8) << 24) | c(16) | c(8) | c(0)
}

/// Scala di HUD e menu in base alla larghezza.
fn text_scale(w: i32) -> i32 {
    match w {
        900.. => 3,
        400.. => 2,
        _ => 1,
    }
}
