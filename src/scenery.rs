//! Cielo, sfondi per tema e terreno/strada/mare con antialiasing.
use crate::game::Run;
use crate::levels::{Level, Mood, Theme};
use crate::renderer::Renderer;
use crate::road::{View, CAM_H};
use crate::sprites::{hash, mix};

fn sample(tex: &[u8], x: f32, y: f32) -> f32 {
    tex[((y as i32 & 255) * 256 + (x as i32 & 255)) as usize] as f32 / 255.0
}

/// Asfalto bagnato: tappe con pioggia o ghiaccio.
pub(crate) fn is_wet(lv: &Level) -> bool {
    lv.mood == Mood::Storm || lv.theme == Theme::Snow
}

impl Renderer {
    /// Profilo morbido con bordo antialias: height restituisce pixel sopra l'orizzonte.
    fn ridge(&mut self, hor: i32, color: u32, snow: f32, height: impl Fn(i32) -> f32) {
        for x in 0..self.w as i32 {
            let h = height(x).max(0.0);
            let top = hor - h as i32;
            self.rect(x, top, 1, h as i32, color);
            self.blend(x, top - 1, color, h.fract());
            if snow > 0.0 && h > snow {
                self.rect(x, top, 1, ((h - snow) * 0.6) as i32 + (hash(x / 3, 1) % 3) as i32, mix(color, 0xFFFFFF, 0.8));
            }
        }
    }

    pub(crate) fn background(&mut self, r: &Run, v: &View, y0: i32) {
        let art = self.art.clone();
        let lv = r.lv();
        let p = lv.pal;
        let (w, hor) = (self.w as i32, v.horizon as i32);
        for y in y0..hor {
            let t = (y - y0) as f32 / (hor - y0).max(1) as f32;
            let k = t * t * 0.4 + t * 0.6;
            if self.fx && y >= self.clip.0 && y < self.clip.1 {
                let span = (hor - y0).max(1) as f32;
                let c = [mix(p.sky_top, p.sky_low, k - 0.6 / span), mix(p.sky_top, p.sky_low, k + 0.6 / span)];
                let base = y as usize * self.w;
                for (x, out) in self.buf[base..base + self.w].iter_mut().enumerate() {
                    *out = c[(x + y as usize) & 1];
                }
            } else {
                self.rect(0, y, w, 1, mix(p.sky_top, p.sky_low, k));
            }
        }
        let span = w as f32;
        let unit = (hor - y0) as f32 / 120.0;
        // posizione del sole o della luna secondo l'ora
        let (at, high) = match lv.mood {
            Mood::Dawn => (0.2, 20.0),
            Mood::Morning => (0.34, 48.0),
            Mood::Noon => (0.55, 78.0),
            Mood::Sunset => (0.7, 22.0),
            Mood::Dusk => (0.82, 9.0),
            Mood::Night => (0.25, 66.0),
            _ => (0.72, 55.0),
        };
        let sx = (span * at + (lv.seed % 61) as f32 - 30.0 - r.scroll * 0.2).rem_euclid(span);
        let sy = hor as f32 - unit * high;
        self.sun_x = sx;
        if self.fx && !matches!(lv.mood, Mood::Storm | Mood::Fog) {
            // alone largo e tenue attorno al sole
            self.glow(sx, sy, 62.0 * unit * 1.6, if lv.mood == Mood::Night { 0x8090D0 } else { 0xFFE0B0 }, 0.38);
        }
        let rad = 15.0 * unit;
        let sun = match lv.mood { Mood::Night => 0xD8E0FF, Mood::Sunset | Mood::Dusk => 0xFFB060, Mood::Dawn => 0xFFD0B0, _ => 0xFFE8A0 };
        let cloudy = matches!(lv.mood, Mood::Storm | Mood::Fog);
        if lv.mood == Mood::Night {
            for i in 0..90 {
                let n = hash(i, lv.seed as i32);
                self.blend((n % w as u32) as i32, y0 + (n / 997 % (hor - y0).max(1) as u32) as i32, 0xFFFFFF, 0.25 + (n % 7) as f32 * 0.1);
            }
        }
        if !cloudy {
            self.glow(sx, sy, rad * 5.0, sun, 0.85);
        }
        for y in (sy - rad) as i32 - 1..(sy + rad) as i32 + if cloudy { -100 } else { 2 } {
            for x in (sx - rad) as i32 - 1..(sx + rad) as i32 + 2 {
                self.blend(x, y, mix(0xFFFFF4, sun, (y as f32 - sy + rad) / (2.0 * rad)), rad - (x as f32 - sx).hypot(y as f32 - sy));
            }
        }
        for i in 0..if cloudy { 9 } else if lv.theme == Theme::Desert { 1 } else { 4 } {
            let cw = span * (0.22 + 0.05 * (i % 3) as f32);
            let x = (i as f32 * span * 0.37 + r.total * 2.0 - r.scroll * 0.4).rem_euclid(span + cw * 2.0) - cw;
            let shade = match lv.mood {
                Mood::Night => (p.sky_top, 0.72),
                Mood::Storm => (0x383F4A, 0.6),
                Mood::Dusk | Mood::Sunset => (p.sky_low, 0.5),
                _ => (p.sky_low, 0.2),
            };
            self.blit(&art.clouds[i % 3], x, y0 as f32 + unit * (38.0 + 15.0 * (i % 3) as f32), cw, shade);
        }
        let noise = &art.noise;
        let far = mix(mix(p.sky_top, 0x102838, 0.4), p.sky_low, 0.6);
        let near = mix(mix(p.sky_top, 0x102838, 0.6), p.sky_low, 0.25);
        let soft = |x: i32, speed: f32, row: f32, zoom: f32| {
            let u = (x as f32 + r.scroll * speed) * zoom / unit;
            let i = u.floor();
            let seed = row + (lv.seed % 251) as f32;
            let a = sample(noise, i, seed);
            let f = u - i;
            let smooth = a + (sample(noise, i + 1.0, seed) - a) * f * f * (3.0 - 2.0 * f);
            // un po' di frastagliatura sul crinale
            smooth + (sample(noise, u * 5.0, seed + 37.0) - 0.5) * 0.07
        };
        match lv.theme {
            Theme::Desert => {
                self.ridge(hor, mix(p.ground, p.sky_low, 0.55), 0.0, |x| unit * (soft(x, 0.3, 21.0, 0.05) * 55.0 - 10.0));
                self.ridge(hor, mix(p.ground, p.sky_low, 0.2), 0.0, |x| unit * (soft(x, 0.8, 111.0, 0.07) * 40.0 - 12.0));
            }
            Theme::Lagoon => {
                self.ridge(hor, mix(0x207858, p.sky_low, 0.5), 0.0, |x| unit * (soft(x, 0.4, 55.0, 0.09) * 70.0 - 24.0));
                self.ridge(hor, mix(0x105838, p.sky_low, 0.2), 0.0, |x| unit * (soft(x, 1.0, 180.0, 0.2) * 44.0 - 20.0));
            }
            Theme::Snow => {
                self.ridge(hor, far, 30.0 * unit, |x| unit * (soft(x, 0.3, 77.0, 0.1) * 90.0 - 14.0));
                self.ridge(hor, mix(0xD8E4F0, near, 0.3), 0.0, |x| unit * (soft(x, 0.8, 140.0, 0.14) * 45.0 - 12.0));
            }
            Theme::Autumn => {
                self.ridge(hor, far, 0.0, |x| unit * (soft(x, 0.3, 27.0, 0.09) * 85.0 - 8.0));
                self.ridge(hor, mix(0xA85028, p.sky_low, 0.3), 0.0, |x| unit * (6.0 + soft(x, 1.0, 160.0, 0.18) * 34.0));
            }
            Theme::Beach => {
                self.ridge(hor, far, 0.0, |x| unit * (soft(x, 0.5, 9.0, 0.12) * 60.0 - 14.0));
            }
            Theme::Cliffs | Theme::Storm => {
                self.ridge(hor, far, 0.0, |x| unit * (soft(x, 0.4, 40.0, 0.1) * 70.0 - 22.0));
                self.ridge(hor, mix(near, 0x804830, 0.4), 0.0, |x| unit * (soft(x, 1.0, 90.0, 0.22) * 90.0 - 45.0));
            }
            Theme::Alpine => {
                self.ridge(hor, far, 52.0 * unit, |x| unit * (soft(x, 0.3, 17.0, 0.11) * 105.0 - 5.0));
                self.ridge(hor, near, 0.0, |x| unit * (soft(x, 0.7, 70.0, 0.16) * 65.0 - 4.0));
                let forest = mix(0x143C2C, p.sky_low, 0.15);
                self.ridge(hor, forest, 0.0, |x| {
                    let u = x + (r.scroll * 1.2) as i32;
                    unit * (8.0 + soft(x, 1.2, 130.0, 0.08) * 14.0 + (6 - (u.rem_euclid(9) - 4).abs()) as f32)
                });
            }
            Theme::Highway => {
                self.ridge(hor, far, 0.0, |x| unit * (soft(x, 0.3, 33.0, 0.07) * 36.0 - 6.0));
                self.ridge(hor, mix(near, 0x301830, 0.5), 0.0, |x| unit * (soft(x, 0.8, 150.0, 0.2) * 26.0 - 6.0));
            }
            Theme::Canyon => {
                // mese: sommita' piatte e fianchi inclinati
                self.ridge(hor, mix(0xA05040, p.sky_low, 0.5), 0.0, |x| unit * ((soft(x, 0.3, 60.0, 0.1) - 0.4) * 260.0).clamp(6.0, 55.0));
                self.ridge(hor, mix(0x8C3820, p.sky_low, 0.2), 0.0, |x| unit * ((soft(x, 0.8, 200.0, 0.14) - 0.5) * 220.0).clamp(3.0, 34.0));
            }
            Theme::City | Theme::Industrial => {
                for (speed, color, size) in [(0.4, far, 1.0), (0.9, near, 0.65)] {
                    let off = (r.scroll * speed) as i32;
                    let cell = (22.0 * unit).max(8.0) as i32;
                    for id in off.div_euclid(cell)..=(off + w).div_euclid(cell) {
                        let n = hash(id, (size * 10.0) as i32);
                        let (x, bw) = (id * cell - off, cell - 2 - (n % 5) as i32);
                        let hh = ((18 + n / 7 % 48) as f32 * size * unit) as i32;
                        self.rect(x, hor - hh, bw, hh, color);
                        match n % 3 {
                            0 => self.rect(x + bw / 2, hor - hh - 8, 1, 8, color),
                            1 => self.glow((x + bw / 2) as f32, (hor - hh) as f32, bw as f32 * 0.5, color, 3.0),
                            _ => self.rect(x + bw / 4, hor - hh - 4, bw / 2, 4, color),
                        }
                        for wy in (hor - hh + 3..hor - 2).step_by(4) {
                            for wx in (x + 2..x + bw - 2).step_by(4) {
                                if hash(wx - x + id * 31, wy - hor) % 4 == 0 {
                                    self.rect(wx, wy, 2, 2, mix(0xFFE080, color, 1.0 - size * 0.8));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn mist(&mut self, v: &View, y0: i32, color: u32) {
        let (top, hor) = (y0 + (v.horizon as i32 - y0) / 3, v.horizon as i32);
        for y in top..hor {
            let a = (y - top) as f32 / (hor - top).max(1) as f32;
            for x in 0..self.w as i32 {
                self.blend(x, y, color, a * 0.85);
            }
        }
    }

    /// Foschia sull'orizzonte: vela fondali e terreno lontano.
    pub(crate) fn atmosphere(&mut self, r: &Run, v: &View, y0: i32, h: i32) {
        let hor = v.horizon as i32;
        let (up, down) = if self.ultra { (h * 10 / 100, h * 3 / 100) } else { (h * 14 / 100, h * 5 / 100) };
        let strength = if self.ultra { 0.45 } else { 0.55 };
        let color = mix(r.lv().pal.sky_low, 0xFFFFFF, if r.lv().mood == Mood::Night { 0.04 } else { 0.18 });
        for y in (hor - up).max(y0)..hor + down {
            let d = if y < hor { (hor - y) as f32 / up as f32 } else { (y - hor) as f32 / down as f32 };
            let a = (1.0 - d).max(0.0).powi(2) * strength;
            for x in 0..self.w as i32 {
                self.blend(x, y, color, a);
            }
        }
    }

    pub(crate) fn road(&mut self, r: &Run, v: &View, y0: i32, y1: i32) {
        let art = self.art.clone();
        let tex = &art.noise;
        let lv = r.lv();
        let p = lv.pal;
        let hw = lv.width;
        let (sun_x, fx, ultra) = (self.sun_x, self.fx, self.ultra);
        let wet = ultra && is_wet(lv);
        let night = lv.mood == Mood::Night;
        let has_sun = !matches!(lv.mood, Mood::Storm | Mood::Fog);
        let glint = if night { 0xC8D8FF } else { 0xFFF4D0 };
        let white_water = |c: u32| if night { mix(c, p.sea, 0.45) } else { c };
        let lanes = lv.lanes;
        let yellow = lv.theme.yellow();
        for y in y0..y1 {
            let found = v.depth(y as f32 + 0.5);
            if found.is_none() && (y as f32) < v.horizon {
                continue;
            }
            let z = found.unwrap_or(400.0);
            let (cx, _, s) = v.project(z, 0.0);
            let world = r.pos + z;
            let fog = lv.haze(z);
            let fade = |c: u32| mix(c, p.sky_low, fog);
            // alternanza delle bande sfumata in base ai metri coperti dalla riga
            let dz = 1.0 / (v.f * (CAM_H / (z * z) + v.k.abs()));
            let phase = (world * std::f32::consts::PI / 6.0).sin() * 1.9 / dz.max(0.05);
            let band = if dz > 5.0 { 0.5 } else { (phase + 0.5).clamp(0.0, 1.0) };
            let detail = ((80.0 - z) / 50.0).clamp(0.0, 1.0);
            let road = fade(mix(p.road, 0, band * 0.06));
            let ground = fade(mix(p.ground, 0, band * 0.07));
            let edge = fade(mix(p.edge, 0xF0F0F0, band));
            let paint = fade(0xF4F4F4);
            let centre = if yellow { fade(0xF8C820) } else { paint };
            let shore = lv.shore.map(|d| hw * 1.16 + d + (world * 0.09 + r.total * 1.5).sin() * 0.6 + (world * 0.031).sin() * 0.9);
            let px = 1.0 / s;
            let base = y as usize * self.w;
            for (x, out) in self.buf[base..base + self.w].iter_mut().enumerate() {
                let u = (x as f32 - cx) * px;
                let a = u.abs();
                // copertura del pixel per un bordo a distanza `edge_at` dal centro
                let cover = |edge_at: f32| ((edge_at - a) * s + 0.5).clamp(0.0, 1.0);
                let mut c = ground;
                if a > hw * 1.1 && detail > 0.0 {
                    let n = sample(tex, u * 14.0, world * 9.0) - 0.5 + (sample(tex, u * 3.0, world * 2.0) - 0.5) * 0.8;
                    c = mix(c, if n > 0.0 { 0xFFFFFF } else { 0 }, n.abs() * 0.35 * detail);
                }
                if lv.theme == Theme::City && u > 0.0 {
                    c = mix(c, fade(0xA8A0A8), cover(hw + 4.0));
                }
                if let Some(shore) = shore {
                    let d = u - shore;
                    if d > -1.8 {
                        if matches!(lv.theme, Theme::Cliffs | Theme::Storm) {
                            c = mix(c, fade(0x503828), ((d + 1.8) * 1.5).clamp(0.0, 1.0));
                        } else {
                            c = mix(c, fade(mix(p.ground, 0x503820, 0.4)), ((d + 1.8) * 0.8).clamp(0.0, 1.0));
                        }
                    }
                    if fx && d > -3.6 && d < 0.2 {
                        let wet = ((d + 3.6) / 3.6).clamp(0.0, 1.0);
                        let ripple = sample(tex, u * 2.0, world * 1.5 + r.total * 3.0);
                        c = mix(c, fade(mix(p.ground, 0x38281C, 0.45)), wet * 0.45);
                        c = mix(c, p.sky_low, wet * wet * (0.12 + ripple * 0.3));
                    }
                    if d > -0.5 {
                        let t = r.total;
                        let swell = ((d * 0.9 + (u * 0.21 + world * 0.13).sin() * 1.6 - t * 1.7).sin() + 1.0) * 0.5;
                        let mut water = mix(p.sea, 0x001830, (d / 35.0).min(0.55));
                        water = mix(water, p.sky_low, swell * swell * 0.22);
                        let g = sample(tex, u * 6.0 + t * 9.0, world * 3.0) + sample(tex, u * 9.0 - t * 7.0, world * 4.0 + t * 5.0);
                        let sunpath = if has_sun { (1.0 - (x as f32 - sun_x).abs() / (self.w as f32 * 0.16)).max(0.0) } else { 0.0 };
                        water = mix(water, glint, ((g - 1.3 + sunpath * 0.35) * 2.0).clamp(0.0, 0.8) * (0.35 + sunpath * 0.65));
                        let foam = (1.0 - (d - 0.3 - swell * 0.5).abs() * 1.4).max(0.0);
                        water = mix(water, white_water(0xF4FCFF), foam * (0.5 + sample(tex, u * 12.0, world * 6.0)));
                        if fx {
                            // fondale che traspare e seconda linea di schiuma
                            let shallow = (1.0 - d / 6.0).clamp(0.0, 1.0);
                            water = mix(water, mix(p.ground, 0x40E0D0, 0.55), shallow * shallow * 0.55);
                            let lace = (1.0 - (d - 2.4 - swell * 1.1).abs() * 2.2).max(0.0);
                            water = mix(water, white_water(0xEAF8FF), lace * sample(tex, u * 9.0, world * 5.0) * 0.8);
                            if ultra {
                                let far_line = (1.0 - (d - 4.6 - swell * 1.6).abs() * 1.6).max(0.0);
                                water = mix(water, 0xF4FCFF, far_line * sample(tex, u * 14.0, world * 9.0) * 0.7);
                                let bubbles = sample(tex, u * 37.0 + r.total * 4.0, world * 23.0);
                                if d < 2.8 && bubbles > 0.66 {
                                    water = mix(water, 0xFFFFFF, (bubbles - 0.66) * 2.4 * (1.0 - d / 2.8));
                                }
                            }
                        }
                        let soft = if fx { 0.55 } else { 1.0 };
                        c = mix(c, fade(water), ((d + 0.5) * s.min(2.0) * soft).clamp(0.0, 1.0));
                    }
                }
                if found.is_some() {
                    let curb = cover(hw * 1.16);
                    if curb > 0.0 {
                        let k = ((a - hw) / (hw * 0.16)).clamp(0.0, 1.0);
                        c = mix(c, mix(edge, 0, k * 0.4), curb);
                    }
                    let asphalt = cover(hw);
                    if asphalt > 0.0 {
                        let mut t = mix(road, 0, (1.0 - (a - hw * 0.45).abs()).max(0.0) * 0.08);
                        if detail > 0.0 {
                            let n = sample(tex, u * 26.0, world * 14.0) - 0.5;
                            t = mix(t, if n > 0.0 { 0xFFFFFF } else { 0 }, n.abs() * 0.3 * detail);
                        }
                        if fx {
                            // ghiaietto fine vicino, chiazze larghe lontano, riflesso verso il sole
                            let fine = sample(tex, u * 63.0, world * 37.0) - 0.5;
                            let patch = sample(tex, u * 2.5, world * 0.7) - 0.5;
                            t = mix(t, if fine > 0.0 { 0xE0E0E8 } else { 0 }, fine.abs() * 0.3 * detail * detail);
                            t = mix(t, if patch > 0.0 { 0xFFFFFF } else { 0 }, patch.abs() * 0.16 * (1.0 - fog));
                            let glare = if has_sun { (1.0 - (x as f32 - sun_x).abs() / (self.w as f32 * 0.22)).max(0.0) } else { 0.0 };
                            t = mix(t, p.sky_low, glare * glare * (z / 90.0).min(1.0) * 0.4);
                        }
                        if wet {
                            let pool = sample(tex, u * 3.0, world * 0.9);
                            let mirror = (pool - 0.42).max(0.0) * 1.6;
                            t = mix(mix(t, 0x000000, 0.12), mix(p.sky_low, 0xFFFFFF, 0.25), mirror * 0.6);
                        }
                        t = mix(t, paint, ((0.09 - (a - hw + 0.3).abs()) * s + 0.5).clamp(0.0, 1.0));
                        for lane in lanes {
                            let line = ((0.08 - (a - hw * lane).abs()) * s + 0.5).clamp(0.0, 1.0);
                            let dashed = if *lane == 0.0 { 1.0 } else { 1.0 - band };
                            t = mix(t, if *lane == 0.0 { centre } else { paint }, line * dashed);
                        }
                        if wet {
                            // alone verticale attorno alle strisce
                            for lane in lanes.iter().copied().chain([1.0 - 0.3 / hw]) {
                                let halo = (1.0 - (a - hw * lane).abs() / 0.45).max(0.0);
                                let shine = sample(tex, u * 40.0, world * 1.3);
                                t = mix(t, 0xE8F4FF, halo * halo * shine * 0.45);
                            }
                        }
                        c = mix(c, t, asphalt);
                    }
                }
                *out = c;
            }
        }
    }
}
