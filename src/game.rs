//! Fisica, traffico, checkpoint, difficolta' e salvataggio.
use crate::levels::{Level, COUNT, LEVELS};
use crate::road::{curve_at, hill_at, PLAYER_W, PLAYER_Z, RAIL_OFFSET};
use std::path::PathBuf;

const GEAR_MAX: [f32; 4] = [24.0, 44.0, 63.0, 81.0]; // m/s
const GEAR_ACC: [f32; 4] = [17.0, 13.0, 9.0, 6.0];
// penalita' base in secondi per tipo di urto
const PEN_RAIL: f32 = 1.0;
const PEN_CAR: f32 = 3.0;
const PEN_PROP: f32 = 5.0;
const IMMUNITY: f32 = 0.9;
// urti con le auto "abbuonati" per tappa (all'inizio, in piu' a fine campagna): NORMALE, DIFFICILE, HARDCORE
const FORGIVEN: [(f32, f32); 3] = [(1.2, 1.4), (0.8, 1.2), (0.3, 0.6)];
pub const COLORS: [u32; 5] = [0x2060E0, 0xF0C020, 0x20A060, 0xE8E8E8, 0x9030B0];

#[derive(Clone, Copy, PartialEq)]
pub enum Difficulty { Normal, Hard, Hardcore }

/// Parametri di gioco per una tappa a una data difficolta'.
pub struct Tuning {
    pub time_factor: f32, // margine sul tempo di riferimento
    pub cushion: f32,     // secondi extra per tappa per assorbire qualche penalita'
    pub carry: f32,       // secondi avanzati che si possono portare oltre il checkpoint
    pub traffic: f32,     // moltiplicatore del numero di auto
    pub cut: f32,         // quanto le auto stringono verso l'interno nelle curve
    pub push: f32,        // forza centrifuga
    pub off_speed: f32,   // oltre questa velocita' l'erba frena
    pub off_drag: f32,
    pub car_keep: f32,    // velocita' conservata dopo un urto con un'auto
    pub prop_keep: f32,   // idem contro pali, alberi, rocce
    pub rail_keep: f32,
    pub scrape: f32,      // decelerazione mentre si striscia il guardrail
    pub weave: f32,       // quanto le auto ondeggiano tra le corsie
    pub draft_bonus: f32, // secondi regalati da uno slipstream
}

impl Difficulty {
    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Normal => "NORMALE",
            Difficulty::Hard => "DIFFICILE",
            Difficulty::Hardcore => "HARDCORE",
        }
    }

    pub fn next(self) -> Difficulty {
        match self {
            Difficulty::Normal => Difficulty::Hard,
            Difficulty::Hard => Difficulty::Hardcore,
            Difficulty::Hardcore => Difficulty::Normal,
        }
    }

    pub fn tuning(self, lv: &Level) -> Tuning {
        let t = lv.progress();
        let i = self as usize;
        let pick = |v: [f32; 3]| v[i];
        // margine piu' contenuto sin dalle prime tappe, tirato nei settori finali
        let ramp = t.powf(0.75);
        let start = pick([1.22, 1.12, 1.05]);
        let end = pick([1.04, 0.98, 0.94]);
        let finale = if lv.id % 5 == 0 { 0.96 } else { 1.0 };
        let welcome = (1.0 - (lv.id - 1) as f32 / 6.0).max(0.0) * pick([0.10, 0.06, 0.0]);
        Tuning {
            time_factor: (start + (end - start) * ramp) * finale + welcome,
            cushion: PEN_CAR * pick([0.5, 0.65, 0.4]) * (FORGIVEN[i].0 + FORGIVEN[i].1 * t),
            carry: pick([5.0, 2.5, 1.0]) * (1.0 - 0.7 * t),
            traffic: pick([0.85, 1.05, 1.25]),
            cut: pick([0.30, 0.60, 0.85]) * (0.4 + 0.6 * t),
            push: pick([0.90, 1.05, 1.18]),
            off_speed: pick([23.0, 17.0, 12.0]) - 4.0 * t,
            off_drag: pick([42.0, 62.0, 82.0]) * (1.0 + 0.5 * t),
            car_keep: pick([0.52, 0.34, 0.22]) - 0.1 * t,
            prop_keep: pick([0.24, 0.10, 0.04]),
            rail_keep: pick([0.84, 0.74, 0.62]),
            scrape: pick([12.0, 22.0, 32.0]),
            weave: pick([0.40, 0.85, 1.05]) * t,
            draft_bonus: pick([0.35, 0.15, 0.0]),
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub gas: bool,
    pub brake: bool,
    pub up: bool,
    pub down: bool,
}

pub struct Car {
    pub s: f32,
    pub x: f32,
    home: f32, // corsia di partenza
    sway: f32, // ampiezza dell'ondeggiamento (m)
    pub speed: f32,
    pub color: u32,
    hit: f32, // ha appena urtato il giocatore: non addebita di nuovo
}

#[derive(Clone, Copy, PartialEq)]
pub enum Event { None, Crash, Checkpoint }

#[derive(Clone, Copy, PartialEq)]
pub enum GameState { Menu, Levels, Options, Playing }

pub struct Run {
    pub braking: bool,
    pub popup: f32,      // quanto resta a schermo l'avviso di penalita'
    pub popup_secs: f32, // secondi tolti
    immunity: f32,       // niente altre penalita' finche' > 0
    charged: f32,        // penalita' base gia' pagata in questa immunita'
    scraping: f32,       // contatto col guardrail ancora in corso
    pub difficulty: Difficulty,
    pub completed: Option<usize>, // tappa appena superata
    pub banner: f32,              // avviso di cambio settore
    pub shake: f32,
    pub sparks: f32,
    pub spark_side: f32,
    pub level: usize,
    pub pos: f32,
    pub x: f32,
    pub speed: f32,
    pub gear: usize,
    pub auto: bool,
    pub time: f32,
    pub total: f32,
    pub score: f64,
    pub cars: Vec<Car>,
    pub slip: f32,
    pub boost: f32,
    pub bump: f32,
    pub msg: f32,
    pub over: bool,
    pub won: bool,
    pub steer: f32,
    pub scroll: f32,
    pub roll: f32,       // rollio laterale visivo (-1..1), da sterzo e curvatura
    pub pitch: f32,      // beccheggio visivo (-1..1), positivo in frenata
    pub vibe: f32,       // fase della micro-vibrazione legata a velocita' e superficie
    pub brake_glow: f32, // fanali di frenata: salita rapida, decays morbido
    pub slip_glow: f32,  // intensita' visiva della scia / slipstream
    rng: u32,
}

impl Run {
    pub fn new(auto: bool, seed: u32, level: usize, difficulty: Difficulty) -> Self {
        let lv = &LEVELS[level];
        let tune = difficulty.tuning(lv);
        let mut r = Run {
            popup: 0.0, popup_secs: 0.0, immunity: 0.0, charged: 0.0, scraping: 0.0, braking: false, difficulty, completed: None, banner: 0.0, shake: 0.0, sparks: 0.0, spark_side: 1.0,
            level, pos: 0.0, x: 0.0, speed: 0.0, gear: 0, auto,
            // partenza da fermo: margine minimo
            time: (lv.time[difficulty as usize] * tune.time_factor + tune.cushion + 1.5).ceil(),
            total: 0.0, score: 0.0, cars: Vec::new(),
            slip: 0.0, boost: 0.0, bump: 0.0, msg: 3.0, over: false, won: false,
            steer: 0.0, scroll: 0.0, roll: 0.0, pitch: 0.0, vibe: 0.0, brake_glow: 0.0, slip_glow: 0.0,
            rng: seed | 1,
        };
        r.spawn_traffic();
        r
    }

    pub fn lv(&self) -> &'static Level {
        &LEVELS[self.level]
    }

    pub fn rpm(&self) -> f32 {
        (self.speed / GEAR_MAX[self.gear]).min(1.1)
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng % 10_000) as f32 / 10_000.0
    }

    fn lane(&mut self) -> f32 {
        ((self.rand() * 3.0) as i32 - 1) as f32 * self.lv().width * 0.68
    }

    /// Nuova auto a distanza `s` (o poco oltre): resta sempre almeno una corsia libera.
    fn car(&mut self, mut s: f32, color: u32) -> Car {
        let lv = self.lv();
        let t = lv.progress();
        let home = self.lane();
        for _ in 0..8 {
            let mut others: Vec<i32> = self.cars.iter()
                .filter(|c| (c.s - s).abs() < 24.0 && (c.home - home).abs() > 0.5)
                .map(|c| c.home.signum() as i32 * (c.home.abs() > 0.5) as i32)
                .collect();
            others.sort_unstable();
            others.dedup();
            if others.len() < 2 {
                break;
            }
            s += 26.0;
        }
        let wavy = self.rand() < 0.3 + 0.4 * t;
        let sway = if wavy { self.difficulty.tuning(lv).weave * lv.width * 0.4 } else { 0.0 };
        // furgoni lenti e sportive veloci: la forbice si allarga con la campagna
        let speed = 24.0 + 6.0 * t + self.rand() * (18.0 + 18.0 * t);
        Car { s, x: home, home, sway, speed, color, hit: 0.0 }
    }

    fn spawn_traffic(&mut self) {
        self.cars.clear();
        let lv = self.lv();
        let n = (lv.traffic as f32 * self.difficulty.tuning(lv).traffic).round().max(1.0) as usize;
        for i in 0..n {
            let s = self.pos + 60.0 + i as f32 * 420.0 / n as f32;
            let car = self.car(s, COLORS[i % COLORS.len()]);
            self.cars.push(car);
        }
    }

    /// Mai un muro sulle tre corsie: l'auto in testa al gruppo accelera e se ne va.
    fn break_walls(&mut self, lv: &Level) {
        let lane = |c: &Car| (c.home / (lv.width * 0.68)).round() as i32 + 1;
        for a in 0..self.cars.len() {
            let head = self.cars[a].s;
            let (mut used, mut fastest) = (1u8 << lane(&self.cars[a]), 0.0f32);
            for c in &self.cars {
                if (0.0..24.0).contains(&(head - c.s)) && lane(c) != lane(&self.cars[a]) {
                    used |= 1 << lane(c);
                    fastest = fastest.max(c.speed);
                }
            }
            if used == 7 {
                self.cars[a].speed = self.cars[a].speed.max(fastest + 7.0);
            }
        }
    }

    /// Toglie secondi al timer. Durante l'immunita' si paga solo l'eventuale differenza
    /// per un urto piu' grave (strisciare il guardrail non protegge da un palo).
    fn penalize(&mut self, base: f32) -> bool {
        let paid = if self.immunity > 0.0 { self.charged } else { 0.0 };
        if base <= paid {
            return false;
        }
        let factor = match self.difficulty {
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 1.3,
            Difficulty::Hardcore => 1.6,
        };
        let secs = (base - paid) * factor;
        self.time = (self.time - secs).max(0.0);
        self.popup_secs = secs;
        self.popup = 1.0;
        self.immunity = IMMUNITY;
        self.charged = base;
        true
    }

    pub fn update(&mut self, i: Input, dt: f32) -> Event {
        if self.over {
            return Event::None;
        }
        let mut ev = Event::None;
        let lv = self.lv();
        let tune = self.difficulty.tuning(lv);
        self.time -= dt;
        self.total += dt;
        for timer in [&mut self.msg, &mut self.bump, &mut self.boost, &mut self.shake, &mut self.sparks, &mut self.banner, &mut self.popup, &mut self.immunity, &mut self.scraping] {
            *timer -= dt;
        }
        if self.time <= 0.0 {
            self.time = 0.0;
            self.over = true;
        }

        if self.auto {
            if self.gear < 3 && self.speed > GEAR_MAX[self.gear] * 0.95 {
                self.gear += 1;
            } else if self.gear > 0 && self.speed < GEAR_MAX[self.gear - 1] * 0.8 {
                self.gear -= 1;
            }
        } else {
            if i.up && self.gear < 3 {
                self.gear += 1;
            }
            if i.down && self.gear > 0 {
                self.gear -= 1;
            }
        }

        // il cambio manuale rende un po' di piu' in accelerazione e punti
        let manual = if self.auto { 1.0 } else { 1.15 };
        self.braking = i.brake;
        // i freni si accendono subito e si spengono con un breve residuo
        let brake_rate = if i.brake { 24.0 } else { 7.5 };
        self.brake_glow += ((i.brake as i32 as f32) - self.brake_glow) * (dt * brake_rate).min(1.0);
        let bonus = if self.boost > 0.0 { 8.0 } else { 0.0 };
        let max = GEAR_MAX[self.gear] + bonus;
        if i.brake {
            self.speed -= 40.0 * dt;
        } else if i.gas && self.speed < max {
            let lugging = self.gear > 0 && self.speed < GEAR_MAX[self.gear - 1] * 0.6;
            let acc = GEAR_ACC[self.gear] * manual * if lugging { 0.35 } else { 1.0 };
            self.speed += (acc + bonus) * dt;
        } else {
            self.speed -= if self.speed > max { 18.0 } else { 7.0 } * dt;
        }
        if self.x.abs() > lv.width && self.speed > tune.off_speed {
            self.speed -= tune.off_drag * dt;
            self.shake = self.shake.max(0.05);
        }
        self.speed = (self.speed - hill_at(lv, self.pos) * 2.5 * dt).max(0.0);

        // sterzo e forza centrifuga: nelle curve strette bisogna rallentare
        self.steer = (i.right as i32 - i.left as i32) as f32;
        let sf = (self.speed / GEAR_MAX[3]).min(1.0);
        let curve = curve_at(lv, self.pos);
        // dinamica della carrozzeria: solo visuale, non tocca la fisica
        let rough = (self.x.abs() > lv.width) as i32 as f32;
        let target_roll = (self.steer * 0.68 + curve * sf * 0.95).clamp(-1.0, 1.0);
        self.roll += (target_roll - self.roll) * (dt * 8.5).min(1.0);
        let target_pitch = if i.brake { 0.9 * sf + 0.1 } else if i.gas { -0.5 * sf } else { -0.08 * sf };
        let pitch_rate = if i.brake { 15.0 } else { 6.5 };
        self.pitch += (target_pitch - self.pitch) * (dt * pitch_rate).min(1.0);
        self.vibe = (self.vibe + dt * (16.0 + self.speed * 0.85 + rough * 34.0 + self.bump * 60.0)) % std::f32::consts::TAU;
        self.x += (self.steer * 10.0 * (sf * 3.0).min(1.0) - curve * tune.push * sf * sf * 6.0) * dt;
        let before = self.pos + PLAYER_Z;
        self.pos += self.speed * dt;

        // guardrail
        let rail = lv.width + RAIL_OFFSET - PLAYER_W * 0.5 - 0.15;
        let (rail_left, rail_right) = lv.rails;
        if (rail_left && self.x < -rail) || (rail_right && self.x > rail) {
            let side = self.x.signum();
            self.x = side * rail;
            if self.speed > 15.0 {
                self.x -= side * 0.25;
                self.sparks = 0.3;
                if self.scraping <= 0.0 && self.penalize(PEN_RAIL) {
                    ev = Event::Crash;
                }
                self.scraping = 0.35;
                self.speed -= tune.scrape * dt * 4.0;
                self.spark_side = side;
                self.shake = 0.15;
                if self.bump <= 0.0 {
                    self.speed *= tune.rail_keep;
                    self.bump = 0.3;
                    ev = Event::Crash;
                }
            }
        }
        // limiti laterali (guardrail o margine estremo)
        let lo = if rail_left { -rail } else { -lv.width - 4.0 };
        let hi = if rail_right { rail } else { lv.width + 4.0 };
        self.x = self.x.clamp(lo, hi);

        // ostacoli solidi su tutto il tratto percorso
        let step = lv.step();
        let after = self.pos + PLAYER_Z;
        for n in ((before - 0.8) / step).ceil() as i32..=((after + 0.8) / step).floor() as i32 {
            for prop in lv.props(n) {
                let reach = prop.hit() + 0.97;
                if (self.x - prop.x).abs() < reach {
                    let inward = -prop.x.signum();
                    self.x = prop.x + inward * (reach + 0.05);
                    if self.speed > 8.0 {
                        self.speed *= tune.prop_keep;
                        self.shake = 0.45;
                        self.sparks = 0.35;
                        self.spark_side = -inward;
                        self.bump = 0.8;
                        self.boost = 0.0;
                        self.penalize(PEN_PROP);
                        ev = Event::Crash;
                    }
                }
            }
        }
        self.scroll += curve * self.speed * dt * 0.15;
        self.score += (self.speed * dt * if self.boost > 0.0 { 20.0 } else { 10.0 } * manual) as f64;

        // traffico, urti e scia
        let mut drafting = false;
        for k in 0..self.cars.len() {
            let car = &mut self.cars[k];
            car.s += car.speed * dt;
            car.hit -= dt;
            let base = car.home * (1.0 - car.sway / lv.width) + car.sway * (car.s / 45.0).sin();
            // nelle curve strette le auto si ammassano sulla traiettoria interna
            let bend = curve_at(lv, car.s);
            let tight = (bend.abs() / 1.6).min(1.0) * tune.cut;
            car.x = base + (bend.signum() * lv.width * 0.68 - base) * tight;
            let dz = car.s - (self.pos + PLAYER_Z);
            let dx = car.x - self.x;
            let (cv, color) = (car.speed, car.color);
            if dz.abs() < 3.0 && dx.abs() < 1.9 {
                let side = car.x - if dx >= 0.0 { 1.95 } else { -1.95 };
                let room = side >= lo && side <= hi;
                if room && (dz.abs() < 1.2 || dx.abs() > 1.1) {
                    self.x = side; // contatto di fianco
                } else if dz >= 0.0 {
                    self.pos = car.s - PLAYER_Z - 3.0; // tamponamento: non si attraversa
                } else {
                    car.s = self.pos + PLAYER_Z - 3.0; // chi segue resta dietro
                }
                // penalita' solo per un urto vero, non per un contatto a pari velocita'
                let fresh = self.cars[k].hit <= 0.0;
                if fresh && self.bump <= 0.0 && (self.speed > cv + 4.0 || dz < 1.2) {
                    // l'auto urtata scappa avanti: niente penalita' a catena
                    self.cars[k].hit = 4.0;
                    self.cars[k].speed = cv + 6.0;
                    self.speed = self.speed.min(cv) * tune.car_keep;
                    self.bump = 1.1;
                    self.shake = 0.35;
                    self.boost = 0.0;
                    self.slip = 0.0;
                    self.score = (self.score - 500.0).max(0.0);
                    self.penalize(PEN_CAR);
                    ev = Event::Crash;
                } else if dz >= 0.0 {
                    self.speed = self.speed.min(cv * 0.95);
                }
            }
            let cs = self.cars[k].s;
            if dz > 3.0 && dz < 30.0 && dx.abs() < 1.4 && self.speed > 35.0 {
                drafting = true;
            }
            let rel = cs - self.pos;
            if !(-10.0..=520.0).contains(&rel) {
                let s = self.pos + 240.0 + self.rand() * 200.0;
                self.cars[k] = self.car(s, color);
            }
        }
        self.break_walls(lv);
        self.slip = (self.slip + if drafting { dt * 0.8 } else { -dt }).clamp(0.0, 1.0);
        if self.slip >= 1.0 {
            self.boost = 2.5;
            self.slip = 0.0;
            self.time += tune.draft_bonus;
            self.score += 1000.0;
        }
        let draft_vis = (self.slip * 0.85 + if self.boost > 0.0 { 1.0 } else { 0.0 }).clamp(0.0, 1.0);
        self.slip_glow += (draft_vis - self.slip_glow) * (dt * 5.5).min(1.0);

        // checkpoint: si prosegue sempre con la tappa successiva
        if self.pos >= lv.length && !self.over {
            self.completed = Some(self.level);
            ev = Event::Checkpoint;
            if self.level + 1 < COUNT {
                self.pos -= lv.length;
                self.level += 1;
                let next = self.lv();
                let t = self.difficulty.tuning(next);
                let grant = (next.time[self.difficulty as usize] * t.time_factor + t.cushion).ceil();
                let carried = self.time.min(t.carry);
                let max_bank = (next.time[self.difficulty as usize] * 1.04).ceil();
                self.time = (carried + grant).min(max_bank);
                self.msg = 3.0;
                if next.sector != lv.sector {
                    self.banner = 4.0;
                }
                self.spawn_traffic();
            } else {
                self.score += self.time as f64 * 1000.0;
                self.over = true;
                self.won = true;
            }
        }
        ev
    }
}

/// Progressi in save.dat (maschere: sbloccate, completate); difficolta' in un file a parte.
pub struct Progress {
    unlocked: u64,
    done: u64,
    path: Option<PathBuf>,
    all: bool, // --unlock-all: tutto giocabile, progressi non salvati
}

fn write_file(path: &std::path::Path, text: String) {
    // se non e' scrivibile si continua in memoria
    let Some(dir) = path.parent() else { return };
    let tmp = path.with_extension("tmp");
    let _ = std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(&tmp, text))
        .and_then(|_| std::fs::rename(&tmp, path));
}

impl Progress {
    pub fn load(all: bool) -> Progress {
        let dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
        Progress::from_path(dir.map(|d| d.join("coast-drive").join("save.dat")), all)
    }

    fn from_path(path: Option<PathBuf>, all: bool) -> Progress {
        let text = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        let mut v = text.split_whitespace().map(|w| u64::from_str_radix(w, 16).unwrap_or(0));
        let mask = (1u64 << COUNT) - 1;
        let unlocked = (v.next().unwrap_or(0) & mask) | 1;
        let done = v.next().unwrap_or(0) & mask;
        // salvataggi precedenti (a bivi): la tappa dopo una completata e' aperta
        let unlocked = unlocked | ((done << 1) & mask);
        Progress { unlocked, done, path, all }
    }

    fn difficulty_path(&self) -> Option<PathBuf> {
        self.path.as_ref().map(|p| p.with_file_name("difficulty"))
    }

    pub fn difficulty(&self) -> Difficulty {
        match self.difficulty_path().and_then(|p| std::fs::read_to_string(p).ok()).as_deref().map(str::trim) {
            Some("NORMALE") => Difficulty::Normal,
            Some("HARDCORE") => Difficulty::Hardcore,
            _ => Difficulty::Hard,
        }
    }

    pub fn set_difficulty(&self, d: Difficulty) {
        if let Some(p) = self.difficulty_path() {
            write_file(&p, d.name().to_string());
        }
    }

    /// Qualita' video salvata (file "video" accanto a save.dat).
    pub fn video(&self) -> Option<String> {
        let path = self.path.as_ref()?.with_file_name("video");
        std::fs::read_to_string(path).ok().map(|t| t.trim().to_string())
    }

    pub fn set_video(&self, name: &str) {
        if let Some(p) = &self.path {
            write_file(&p.with_file_name("video"), name.to_string());
        }
    }

    pub fn complete(&mut self, i: usize) {
        self.done |= 1 << i;
        self.unlocked |= 1 << i;
        if i + 1 < COUNT {
            self.unlocked |= 1 << (i + 1);
        }
        if let (false, Some(path)) = (self.all, &self.path) {
            write_file(path, format!("{:x} {:x}\n", self.unlocked, self.done));
        }
    }

    pub fn can_play(&self, i: usize) -> bool {
        self.all || self.unlocked & (1 << i) != 0
    }

    /// 0 = bloccata, 1 = sbloccata, 2 = completata
    pub fn status(&self, i: usize) -> u8 {
        if self.done & (1 << i) != 0 { 2 } else { self.can_play(i) as u8 }
    }

    /// Inizio del settore piu' avanzato raggiunto.
    pub fn start_level(&self) -> usize {
        (0..COUNT).step_by(5).rev().find(|i| self.unlocked & (1 << i) != 0).unwrap_or(0)
    }
}
