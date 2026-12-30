//! Sprite generati all'avvio: forme disegnate a 2x e poi ridotte (antialiasing + mipmap).
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>, // 0xAARRGGBB
}
pub type Mips = Vec<Sprite>;
type P = (f32, f32);

/// 1 = sprite normali, 2 = risoluzione doppia (ULTRA).
pub static DETAIL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let c = |sh: u32| {
        let (x, y) = (((a >> sh) & 255) as f32, ((b >> sh) & 255) as f32);
        ((x + (y - x) * t) as u32) << sh
    };
    c(16) | c(8) | c(0)
}

pub fn hash(x: i32, y: i32) -> u32 {
    let h = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1);
    (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b) >> 8
}

const fn solid(c: u32) -> u32 {
    0xFF00_0000 | c
}

fn alpha(c: u32, a: f32) -> u32 {
    ((a.clamp(0.0, 255.0) as u32) << 24) | c
}

struct Canvas {
    m: f32, // campioni per unita' di disegno
    w: usize,
    h: usize,
    px: Vec<u32>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        let m = 2 * DETAIL.load(std::sync::atomic::Ordering::Relaxed);
        Canvas { m: m as f32, w: w * m, h: h * m, px: vec![0; w * h * m * m] }
    }

    fn put(&mut self, x: usize, y: usize, s: u32) {
        let d = self.px[y * self.w + x];
        let (sa, da) = (s >> 24, d >> 24);
        let rest = da * (255 - sa) / 255;
        let oa = sa + rest;
        if oa == 0 {
            return;
        }
        let c = |sh: u32| ((((s >> sh) & 255) * sa + ((d >> sh) & 255) * rest) / oa) << sh;
        self.px[y * self.w + x] = (oa << 24) | c(16) | c(8) | c(0);
    }

    fn poly(&mut self, pts: &[P], f: impl Fn(f32, f32) -> u32) {
        let low = pts.iter().fold(f32::MAX, |a, p| a.min(p.1));
        let high = pts.iter().fold(0.0f32, |a, p| a.max(p.1));
        for y in (low * self.m).max(0.0) as usize..((high * self.m) as usize + 1).min(self.h) {
            let yc = (y as f32 + 0.5) / self.m;
            let mut xs = Vec::new();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if (a.1 <= yc) != (b.1 <= yc) {
                    xs.push(a.0 + (yc - a.1) * (b.0 - a.0) / (b.1 - a.1));
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for s in xs.chunks_exact(2) {
                let (x0, x1) = ((s[0] * self.m).max(0.0).round(), (s[1] * self.m).max(0.0).round());
                for x in x0 as usize..(x1 as usize).min(self.w) {
                    self.put(x, y, f(x as f32 / self.m, yc));
                }
            }
        }
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.poly(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], |_, _| c);
    }

    /// f riceve la distanza normalizzata dal centro (0..1).
    fn ellipse(&mut self, c: P, rx: f32, ry: f32, f: impl Fn(f32) -> u32) {
        let k = self.m;
        let range = |m: f32, r: f32, max: usize| (((m - r) * k).max(0.0) as usize)..(((m + r) * k + 1.0).max(0.0) as usize).min(max);
        for y in range(c.1, ry, self.h) {
            for x in range(c.0, rx, self.w) {
                let d = ((x as f32 / k - c.0) / rx).hypot((y as f32 / k - c.1) / ry);
                if d <= 1.0 {
                    self.put(x, y, f(d));
                }
            }
        }
    }

    fn finish(self) -> Mips {
        let mut mips = vec![half(self.w, self.h, &self.px)];
        while mips[mips.len() - 1].w > 12 {
            let l = &mips[mips.len() - 1];
            let next = half(l.w, l.h, &l.px);
            mips.push(next);
        }
        mips
    }
}

fn half(w: usize, h: usize, src: &[u32]) -> Sprite {
    let (nw, nh) = (w / 2, h / 2);
    let mut px = vec![0; nw * nh];
    for y in 0..nh {
        for x in 0..nw {
            let i = y * 2 * w + x * 2;
            let q = [src[i], src[i + 1], src[i + w], src[i + w + 1]];
            let a: u32 = q.iter().map(|p| p >> 24).sum();
            if a > 0 {
                let c = |sh: u32| (q.iter().map(|p| ((p >> sh) & 255) * (p >> 24)).sum::<u32>() / a) << sh;
                px[y * nw + x] = ((a / 4) << 24) | c(16) | c(8) | c(0);
            }
        }
    }
    Sprite { w: nw, h: nh, px }
}

/// Auto vista da dietro (200x120). lean: -1 sinistra, 0 dritta, 1 destra.
pub fn car(color: u32, lean: f32) -> Mips {
    let mut c = Canvas::new(200, 120);
    let (hi, lo) = (mix(color, 0xFFFFFF, 0.55), mix(color, 0x000000, 0.55));
    c.ellipse((100.0, 106.0), 99.0, 13.0, |d| alpha(0, (1.0 - d * d) * 230.0));
    for x in [16.0, 148.0] {
        c.poly(&[(x, 76.0), (x + 6.0, 70.0), (x + 30.0, 70.0), (x + 36.0, 76.0), (x + 36.0, 106.0), (x + 30.0, 112.0), (x + 6.0, 112.0), (x, 106.0)],
            |px, _| solid(mix(0x383838, 0x050505, ((px - x - 12.0) / 24.0).abs())));
        for k in 0..5 {
            c.rect(x + 5.0 + k as f32 * 6.0, 98.0, 2.0, 13.0, solid(0x404040));
        }
    }
    let body = |px: f32, y: f32| {
        let base = if y < 62.0 { mix(hi, color, (y - 46.0) / 16.0) } else { mix(color, lo, (y - 68.0) / 30.0) };
        let gloss = (1.0 - (y - 57.0).abs() / 4.0).max(0.0) * 0.6;
        let mut c = mix(base, 0xFFFFFF, gloss);
        c = mix(c, 0xB0D8FF, (1.0 - (y - 50.0).abs() / 5.0).max(0.0) * 0.35);
        c = mix(c, 0xFFB070, (1.0 - (y - 93.0).abs() / 4.0).max(0.0) * 0.28);
        let spot = (1.0 - ((px - 58.0) / 22.0).hypot((y - 55.0) / 5.0)).max(0.0);
        c = mix(c, 0xFFFFFF, spot * 0.75);
        solid(mix(c, lo, ((px - 100.0).abs() - 60.0) / 40.0))
    };
    let o = lean * 2.0;
    c.poly(&[(12.0 + o, 68.0), (18.0 + o, 56.0), (30.0 + o, 50.0), (60.0 + o, 46.0), (140.0 + o, 46.0), (170.0 + o, 50.0), (182.0 + o, 56.0), (188.0 + o, 68.0), (187.0 + o, 88.0), (178.0 + o, 98.0), (22.0 + o, 98.0), (13.0 + o, 88.0)], body);
    if lean != 0.0 {
        // fianco visibile in curva, interamente contenuto nella sagoma
        let at = |dx: f32, y: f32| (100.0 + o - lean * dx, y);
        c.poly(&[at(66.0, 48.0), at(77.0, 52.0), at(86.0, 65.0), at(86.0, 87.0), at(77.0, 97.0), at(70.0, 97.0)], |_, y| solid(mix(mix(color, lo, 0.45), lo, (y - 55.0) / 40.0)));
        c.poly(&[at(69.0, 53.0), at(75.0, 54.0), at(83.0, 66.0), at(80.0, 67.0)], |_, _| solid(hi));
    }
    let t = lean * 6.0;
    c.poly(&[(44.0 + o, 50.0), (55.0 + t, 26.0), (63.0 + t, 17.0), (76.0 + t, 12.0), (124.0 + t, 12.0), (137.0 + t, 17.0), (145.0 + t, 26.0), (156.0 + o, 50.0)],
        |_, y| solid(mix(hi, color, (y - 12.0) / 14.0)));
    c.poly(&[(55.0 + o, 46.0), (64.0 + t, 26.0), (74.0 + t, 19.0), (126.0 + t, 19.0), (136.0 + t, 26.0), (145.0 + o, 46.0)], |px, y| {
        let glass = mix(0x9CD8F8, 0x101830, (y - 19.0) / 24.0);
        let k = px - t + y * 0.9;
        solid(if (105.0..117.0).contains(&k) || (122.0..126.0).contains(&k) { mix(glass, 0xFFFFFF, 0.45) } else { glass })
    });
    c.rect(24.0 + o, 61.0, 152.0, 17.0, solid(0x18181C));
    for x in [42.0 + o, 158.0 + o] {
        c.ellipse((x, 69.5), 26.0, 13.0, |d| alpha(0xFF2010, (1.0 - d) * 150.0));
        c.ellipse((x, 69.5), 16.0, 6.5, |d| solid(mix(0xFFE0A0, 0xC00808, d * 1.4)));
    }
    c.rect(81.0 + o, 80.0, 38.0, 13.0, solid(0xF4F4E8));
    for (i, ch) in "CD26".chars().enumerate() {
        let g = crate::font::glyph(ch);
        for (row, bits) in g.iter().enumerate() {
            for col in 0..5 {
                if bits & (16 >> col) != 0 {
                    c.rect(85.0 + o + (i * 8 + col) as f32, 83.0 + row as f32, 1.0, 1.0, solid(0x102060));
                }
            }
        }
    }
    for x in [56.0, 68.0, 132.0, 144.0] {
        c.ellipse((x + o, 95.0), 5.0, 4.0, |d| solid(if d < 0.6 { 0x080808 } else { 0xB8B8C0 }));
    }
    c.finish()
}

fn bez(a: P, b: P, c: P, t: f32) -> P {
    let u = 1.0 - t;
    (u * u * a.0 + 2.0 * u * t * b.0 + t * t * c.0, u * u * a.1 + 2.0 * u * t * b.1 + t * t * c.1)
}

pub fn building(wall: u32, seed: i32) -> Mips {
    let mut c = Canvas::new(128, 200);
    let top = 14.0 + (seed * 17 % 30) as f32;
    c.poly(&[(8.0, top), (102.0, top), (102.0, 200.0), (8.0, 200.0)], |_, y| solid(mix(mix(wall, 0xFFFFFF, 0.25), mix(wall, 0, 0.3), y / 200.0)));
    c.poly(&[(102.0, top), (120.0, top + 10.0), (120.0, 200.0), (102.0, 200.0)], |_, _| solid(mix(wall, 0, 0.5)));
    c.rect(4.0, top - 6.0, 102.0, 7.0, solid(mix(wall, 0xFFFFFF, 0.5)));
    c.rect(50.0, top - 14.0, 2.0, 9.0, solid(0x303030));
    let mut y = top + 9.0;
    let mut row = 0;
    while y < 160.0 {
        for col in 0..5 {
            let lit = hash(col + seed * 9, row) % 5 < 2;
            let x = 15.0 + col as f32 * 17.0;
            c.rect(x - 1.0, y - 1.0, 13.0, 15.0, solid(mix(wall, 0, 0.45)));
            c.poly(&[(x, y), (x + 11.0, y), (x + 11.0, y + 13.0), (x, y + 13.0)], |_, yy| {
                let t = (yy - y) / 13.0;
                solid(if lit { mix(0xFFF8C0, 0xF0A030, t) } else { mix(0x6888B0, 0x182038, t) })
            });
        }
        y += 19.0;
        row += 1;
    }
    for k in 0..10 {
        c.rect(8.0 + k as f32 * 9.4, 170.0, 9.4, 10.0, solid(if k % 2 == 0 { 0xE03838 } else { 0xF8F0E0 }));
    }
    c.rect(22.0, 182.0, 66.0, 18.0, solid(0x203048));
    c.finish()
}

/// Rumore morbido ripetibile 256x256.
pub fn noise_tex() -> Vec<u8> {
    let value = |x: i32, y: i32, cell: i32| {
        let n = 256 / cell;
        let (ix, iy) = (x / cell, y / cell);
        let (fx, fy) = ((x % cell) as f32 / cell as f32, (y % cell) as f32 / cell as f32);
        let h = |a: i32, b: i32| (hash(a % n, b % n) & 255) as f32;
        let top = h(ix, iy) + (h(ix + 1, iy) - h(ix, iy)) * fx;
        let bot = h(ix, iy + 1) + (h(ix + 1, iy + 1) - h(ix, iy + 1)) * fx;
        top + (bot - top) * fy
    };
    (0..65536).map(|i| (value(i % 256, i / 256, 4) * 0.6 + value(i % 256, i / 256, 16) * 0.4) as u8).collect()
}

pub fn lamp(dir: f32) -> Mips {
    let mut c = Canvas::new(120, 260);
    let end = 60.0 + dir * 44.0;
    c.rect(57.0, 24.0, 6.0, 236.0, solid(0x8890A0));
    c.poly(&[(60.0, 20.0), (end, 12.0), (end, 17.0), (60.0, 30.0)], |_, _| solid(0x8890A0));
    c.ellipse((end, 24.0), 16.0, 22.0, |d| alpha(0xFFE890, (1.0 - d) * 200.0));
    c.ellipse((end, 17.0), 11.0, 5.0, |d| solid(mix(0xFFFFFF, 0xFFD060, d)));
    c.finish()
}

pub fn billboard(word: &str, back: u32) -> Mips {
    let mut c = Canvas::new(200, 130);
    for x in [40.0, 152.0] {
        c.rect(x, 80.0, 8.0, 50.0, solid(0x50545C));
    }
    c.rect(4.0, 4.0, 192.0, 84.0, solid(0xF0F0F0));
    c.poly(&[(9.0, 9.0), (191.0, 9.0), (191.0, 83.0), (9.0, 83.0)], |_, y| solid(mix(back, 0x101020, (y - 9.0) / 110.0)));
    let x0 = 100.0 - word.len() as f32 * 15.0;
    for (i, ch) in word.chars().enumerate() {
        for (row, bits) in crate::font::glyph(ch).iter().enumerate() {
            for col in 0..5 {
                if bits & (16 >> col) != 0 {
                    c.rect(x0 + (i * 30 + col * 5) as f32, 28.0 + row as f32 * 5.0, 5.0, 5.0, solid(0xFFF8C0));
                }
            }
        }
    }
    c.finish()
}

pub fn containers(seed: i32) -> Mips {
    let mut c = Canvas::new(180, 130);
    let colors = [0xB83830, 0x2868A8, 0xD89820, 0x388858, 0x787880];
    for (row, n) in [(0, 2), (1, 2), (2, 1)] {
        for k in 0..n {
            let (x, y) = (4.0 + k as f32 * 88.0 + row as f32 * 6.0, 90.0 - row as f32 * 38.0);
            let col = colors[hash(seed * 5 + k, row) as usize % 5];
            c.rect(x, y, 84.0, 36.0, solid(mix(col, 0, 0.45)));
            for r in 0..10 {
                c.rect(x + 3.0 + r as f32 * 8.0, y + 3.0, 5.0, 30.0, solid(mix(col, 0xFFFFFF, if r % 2 == 0 { 0.18 } else { 0.0 })));
            }
        }
    }
    c.finish()
}

pub fn crane() -> Mips {
    let mut c = Canvas::new(180, 240);
    let col = solid(0xD8A018);
    for x in [50.0, 92.0] {
        c.rect(x, 40.0, 7.0, 200.0, col);
    }
    for k in 0..6 {
        let y = 60.0 + k as f32 * 30.0;
        c.poly(&[(56.0, y), (92.0, y + 26.0), (92.0, y + 30.0), (56.0, y + 4.0)], |_, _| col);
    }
    c.rect(10.0, 28.0, 166.0, 12.0, col);
    c.poly(&[(70.0, 4.0), (176.0, 28.0), (170.0, 30.0), (72.0, 10.0)], |_, _| col);
    c.rect(68.0, 4.0, 6.0, 26.0, col);
    c.rect(150.0, 40.0, 2.0, 50.0, solid(0x303030));
    c.rect(140.0, 90.0, 22.0, 14.0, solid(0x903020));
    c.finish()
}

/// Sequenza pseudocasuale ripetibile per le varianti.
struct Rng(i32, i32);
impl Rng {
    fn next(&mut self, a: f32, b: f32) -> f32 {
        self.1 += 1;
        a + (hash(self.0 * 131 + 7, self.1) % 1000) as f32 / 1000.0 * (b - a)
    }
}

pub fn palm(dir: f32, seed: i32) -> Mips {
    let mut r = Rng(seed, 0);
    let mut c = Canvas::new(180, 250);
    let base = (90.0, 247.0);
    let ctrl = (90.0 - dir * r.next(16.0, 42.0), r.next(145.0, 180.0));
    let top = (90.0 + dir * r.next(4.0, 26.0), r.next(70.0, 92.0));
    c.ellipse((90.0, 244.0), 36.0, 6.0, |d| alpha(0, (1.0 - d) * 160.0));
    // tronco: anelli irregolari, piu' grosso al piede
    for i in 0..30 {
        let t = i as f32 / 30.0;
        let (a, b) = (bez(base, ctrl, top, t), bez(base, ctrl, top, t + 0.038));
        let w = 10.5 - t * 6.0 + (1.0 - t * 6.0).max(0.0) * 4.0 + r.next(-0.6, 0.9);
        let tone = r.next(0.0, 0.3);
        c.poly(&[(a.0 - w, a.1), (a.0 + w, a.1), (b.0 + w * 0.82, b.1), (b.0 - w * 0.82, b.1)], |x, y| {
            let shade = mix(mix(0xD0A870, 0x48301A, (x - a.0 + w) / (2.0 * w)), 0x604020, tone);
            solid(if a.1 - y < 2.0 { mix(shade, 0, 0.45) } else { shade })
        });
    }
    let fronds = 8 + (seed % 3);
    for n in 0..fronds {
        let angle = n as f32 / fronds as f32 * std::f32::consts::TAU + r.next(-0.3, 0.3);
        let reach = r.next(60.0, 86.0);
        let dry = n == seed % fronds && seed % 2 == 0;
        let (dx, dy) = (angle.cos() * reach, angle.sin() * reach * 0.55 + if dry { 45.0 } else { r.next(-8.0, 22.0) });
        let mid = (top.0 + dx * 0.5, top.1 + dy * 0.25 - r.next(28.0, 48.0));
        let end = (top.0 + dx, top.1 + dy);
        let hue = r.next(0.0, 1.0);
        for k in 0..22 {
            let t = k as f32 / 22.0;
            let (p, q) = (bez(top, mid, end, t), bez(top, mid, end, t + 0.06));
            let (tx, ty) = (q.0 - p.0, q.1 - p.1);
            let len = tx.hypot(ty).max(0.1);
            for side in [-1.0, 1.0] {
                let leaf = 25.0 * (1.0 - t * 0.7) * r.next(0.7, 1.15);
                let tip = (p.0 - side * ty / len * leaf * 0.65 + tx * 1.3, p.1 + side * tx / len * leaf * 0.65 + leaf * 0.55);
                let col = if dry { 0xA88838 } else if side * dx > 0.0 { mix(0x125228, 0x2C6820, hue) } else { mix(0x2C9838, 0x78B830, hue) };
                c.poly(&[p, q, tip], |_, _| solid(mix(col, 0x0A2414, t * 0.45)));
            }
            c.poly(&[(p.0, p.1 - 1.1), (q.0, q.1 - 1.1), (q.0, q.1 + 1.1), (p.0, p.1 + 1.1)], |_, _| solid(if dry { 0xC8A850 } else { 0xB0D060 }));
        }
    }
    for _ in 0..4 {
        let at = (top.0 + r.next(-10.0, 10.0), top.1 + r.next(2.0, 12.0));
        c.ellipse(at, 6.5, 7.0, |d| solid(mix(0xB07840, 0x382008, d)));
    }
    c.finish()
}

/// Abete: ciocche di aghi sovrapposte, chioma asimmetrica.
pub fn pine(snow: bool, seed: i32) -> Mips {
    let mut r = Rng(seed + 40, 0);
    let mut c = Canvas::new(130, 220);
    let lean = r.next(-7.0, 7.0);
    let (left, right) = (r.next(0.8, 1.1), r.next(0.8, 1.1));
    c.ellipse((65.0, 214.0), 40.0, 6.0, |d| alpha(0, (1.0 - d) * 180.0));
    c.poly(&[(60.0, 216.0), (63.0, 60.0), (67.0, 60.0), (71.0, 216.0)], |x, _| solid(mix(0x6C4828, 0x2C1C10, (x - 60.0) / 11.0)));
    let layers = 26;
    for i in 0..layers {
        let t = i as f32 / layers as f32;
        let y = 12.0 + t * 170.0 + r.next(-3.0, 3.0);
        let cx = 65.0 + lean * (1.0 - t);
        for side in [-1.0f32, 1.0] {
            let reach = (6.0 + t * 52.0) * r.next(0.6, 1.12) * if side < 0.0 { left } else { right };
            let droop = 7.0 + t * 12.0 + r.next(-3.0, 4.0);
            let tone = r.next(0.0, 1.0);
            let lit = if side < 0.0 { mix(0x3C8850, 0x5C9C48, tone) } else { mix(0x1C5438, 0x28603C, tone) };
            let pts = [
                (cx, y - 7.0), (cx + side * reach * 0.45, y - 1.0), (cx + side * reach, y + droop),
                (cx + side * reach * 0.72, y + droop - 1.0), (cx + side * reach * 0.6, y + droop + 6.0),
                (cx + side * reach * 0.4, y + droop * 0.5 + 3.0), (cx + side * reach * 0.22, y + droop + 3.0), (cx, y + 9.0),
            ];
            c.poly(&pts, |_, py| solid(mix(lit, 0x08221A, (py - y) / (droop + 8.0))));
            if snow {
                c.poly(&[(cx, y - 7.0), (cx + side * reach * 0.45, y - 1.0), (cx + side * reach * 0.95, y + droop - 1.0), (cx + side * reach * 0.4, y + 3.0)],
                    |_, py| solid(mix(0xFFFFFF, 0x98B4C8, (py - y + 6.0) / (droop + 4.0))));
            }
        }
    }
    c.finish()
}

/// Roccia: contorno spezzato, facce in luce e in ombra, crepe e detriti.
pub fn rock(color: u32, seed: i32) -> Mips {
    let mut r = Rng(seed + 80, 0);
    let mut c = Canvas::new(180, 130);
    // base sull'ultima riga della tela: nessun margine trasparente sotto la roccia
    let base = 130.0;
    let peak = r.next(62.0, 118.0);
    let mut pts: Vec<P> = vec![(8.0, base)];
    for k in 1..16 {
        let x = 8.0 + k as f32 * 10.6;
        let t = if x < peak { (x - 8.0) / (peak - 8.0) } else { (174.0 - x) / (174.0 - peak) };
        let h = t.max(0.0).powf(r.next(0.35, 0.8)) * r.next(90.0, 116.0);
        pts.push((x + r.next(-4.0, 4.0), base - h.max(8.0)));
    }
    pts.push((174.0, base));
    let noise = noise_tex();
    let grain = |x: f32, y: f32| noise[((y * 3.0) as usize & 255) * 256 + ((x * 2.0) as usize & 255)] as f32 / 255.0 - 0.5;
    c.poly(&pts, |x, y| {
        let n = grain(x, y);
        let strata = ((y + x * 0.18 + n * 16.0) * 0.3).sin() * 0.08;
        solid(mix(mix(color, 0xFFF0D8, 0.28 - x / 480.0), 0, y / 260.0 + n * 0.35 + strata))
    });
    // facce: ogni spigolo del profilo scende verso la base
    for k in 2..pts.len() - 2 {
        if r.next(0.0, 1.0) < 0.55 {
            let (a, b) = (pts[k], pts[k + 1]);
            let foot = (b.0 + r.next(-12.0, 20.0), r.next(a.1 + 20.0, base).min(base));
            let shadow = a.0 > peak - 10.0;
            c.poly(&[a, b, foot], |x, y| alpha(if shadow { 0 } else { 0xFFF4E0 }, (if shadow { 70.0 } else { 45.0 }) * (1.0 + grain(x, y))));
            c.poly(&[a, (a.0 + 1.6, a.1), foot], |_, _| alpha(0, 110.0));
        }
    }
    for _ in 0..9 {
        let at = (r.next(14.0, 166.0), base - r.next(3.0, 6.0));
        let size = r.next(3.0, 7.5);
        c.ellipse(at, size, size * 0.45, |d| solid(mix(mix(color, 0xFFFFFF, 0.15), 0x201810, d * 0.8)));
    }
    c.finish()
}

pub fn tree(light: u32, dark: u32, seed: i32) -> Mips {
    let mut r = Rng(seed + 120, 0);
    let mut c = Canvas::new(160, 200);
    c.ellipse((80.0, 194.0), 48.0, 6.0, |d| alpha(0, (1.0 - d) * 170.0));
    let lean = r.next(-12.0, 12.0);
    let bark = |x: f32, _: f32| solid(mix(0x906848, 0x302014, (x - 68.0) / 24.0));
    c.poly(&[(72.0, 196.0), (76.0 + lean, 96.0), (83.0 + lean, 96.0), (90.0, 196.0)], bark);
    for side in [-1.0f32, 1.0] {
        let y = r.next(108.0, 142.0);
        let end = (80.0 + lean + side * r.next(28.0, 48.0), y - r.next(30.0, 50.0));
        c.poly(&[(78.0 + lean * 0.6, y), end, (end.0 + 3.0, end.1 + 2.0), (82.0 + lean * 0.6, y + 9.0)], bark);
    }
    let width = r.next(48.0, 66.0);
    for i in 0..150 {
        let (a, d) = (r.next(0.0, std::f32::consts::TAU), r.next(0.0, 1.0).sqrt());
        let at = (80.0 + lean + a.cos() * d * width, 72.0 + a.sin() * d * 56.0);
        // le ciocche disegnate dopo (in basso) restano in ombra, quelle alte in luce
        let shade = ((at.1 - 30.0) / 100.0 + (at.0 - 80.0) / 260.0 + r.next(-0.18, 0.18)).clamp(0.0, 1.0);
        let col = mix(mix(light, dark, shade), if i % 7 == 0 { 0xF8D850 } else { dark }, 0.2);
        let size = r.next(5.0, 12.0);
        c.ellipse(at, size, size * r.next(0.6, 0.95), |d| solid(mix(col, dark, d * d * 0.55)));
    }
    c.finish()
}

pub fn cactus(seed: i32) -> Mips {
    let mut r = Rng(seed + 160, 0);
    let mut c = Canvas::new(120, 180);
    c.ellipse((60.0, 174.0), 36.0, 6.0, |d| alpha(0, (1.0 - d) * 180.0));
    // colonna con punta tonda e costolature
    let column = |c: &mut Canvas, x: f32, top: f32, bottom: f32, half: f32| {
        let col = move |px: f32| {
            let t = (px - x + half) / (2.0 * half);
            let rib = if ((t * 5.0).fract() - 0.5).abs() < 0.14 { 0.28 } else { 0.0 };
            solid(mix(mix(0x78B860, 0x1C4428, t), 0x102818, rib))
        };
        c.poly(&[(x - half, top), (x + half, top), (x + half * 0.95, bottom), (x - half * 0.95, bottom)], |px, _| col(px));
        for k in 0..6 {
            let a = k as f32 / 6.0;
            let w = half * (1.0 - a * a).sqrt();
            c.poly(&[(x - w, top - a * half), (x + w, top - a * half), (x + w * 0.8, top - (a + 0.17) * half), (x - w * 0.8, top - (a + 0.17) * half)], |px, _| col(px));
        }
    };
    let trunk = r.next(30.0, 60.0);
    column(&mut c, 60.0, trunk, 175.0, 11.0);
    for side in [-1.0f32, 1.0] {
        if seed % 3 != 0 || side > 0.0 {
            let y = r.next(80.0, 125.0);
            let x = 60.0 + side * r.next(26.0, 36.0);
            c.poly(&[(60.0, y), (x, y - 2.0), (x, y + 12.0), (60.0, y + 14.0)], |_, py| solid(mix(0x58A048, 0x1C4428, (py - y) / 14.0)));
            column(&mut c, x, y - r.next(22.0, 48.0), y + 12.0, 7.5);
        }
    }
    if seed % 2 == 0 {
        for k in 0..3 {
            c.ellipse((56.0 + k as f32 * 4.0, trunk - 10.0 + (k % 2) as f32 * 2.0), 3.5, 3.0, |d| solid(mix(0xFFF0A0, 0xE03880, d)));
        }
    }
    c.finish()
}

pub fn cloud(seed: i32) -> Mips {
    let mut r = Rng(seed + 200, 0);
    let mut c = Canvas::new(160, 60);
    c.ellipse((80.0, 42.0), 74.0, 12.0, |d| alpha(0xE8EEF8, (1.0 - d * d) * 130.0));
    for _ in 0..16 {
        let x = r.next(34.0, 126.0);
        let size = r.next(10.0, 24.0) * (1.0 - (x - 80.0).abs() / 110.0);
        let y = 40.0 - size * r.next(0.3, 0.8);
        c.ellipse((x, y), size * 1.35, size, |d| alpha(0xFFFFFF, (1.0 - d * d) * 105.0));
    }
    c.finish()
}

/// Casetta a un piano con tetto a falde (mare, campagna, montagna).
pub fn cabin() -> Mips {
    let mut c = Canvas::new(150, 110);
    // muri e porta arrivano all'ultima riga (110): la base poggia sul bordo dello sprite
    c.poly(&[(18.0, 48.0), (108.0, 48.0), (108.0, 110.0), (18.0, 110.0)], |_, y| solid(mix(0xE8C898, 0x906840, (y - 48.0) / 62.0 + if (y as i32) % 9 < 1 { 0.3 } else { 0.0 })));
    c.poly(&[(108.0, 48.0), (134.0, 56.0), (134.0, 108.0), (108.0, 110.0)], |_, _| solid(0x6C4830));
    c.poly(&[(8.0, 52.0), (60.0, 14.0), (118.0, 52.0)], |x, y| solid(mix(0xB84830, 0x581C14, (y - 14.0) / 46.0 + (x - 60.0) / 200.0)));
    c.poly(&[(60.0, 14.0), (92.0, 18.0), (142.0, 60.0), (118.0, 52.0)], |_, _| solid(0x6C241C));
    for x in [28.0, 82.0] {
        c.rect(x - 2.0, 62.0, 22.0, 20.0, solid(0xF0E8D8));
        c.poly(&[(x, 64.0), (x + 18.0, 64.0), (x + 18.0, 80.0), (x, 80.0)], |_, y| solid(mix(0xFFE898, 0x485878, (y - 64.0) / 16.0)));
    }
    c.rect(54.0, 72.0, 18.0, 38.0, solid(0x4C2C18));
    c.finish()
}
