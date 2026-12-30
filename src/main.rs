mod audio;
mod font;
mod game;
mod levels;
mod renderer;
mod road;
mod scenery;
mod sprites;

use game::{Difficulty, Event, GameState, Input, Progress, Run};
use levels::COUNT;
use minifb::{Key, KeyRepeat, Scale, ScaleMode, Window, WindowOptions};
use renderer::Renderer;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
enum Quality { Low, Medium, High, Ultra }

impl Quality {
    fn size(self) -> (usize, usize) {
        match self {
            Quality::Low => (320, 200),
            Quality::Medium => (480, 270),
            Quality::High => (640, 360),
            Quality::Ultra => (960, 540),
        }
    }
    /// Dimensione dell'immagine consegnata alla finestra.
    fn output(self) -> (usize, usize) {
        match self {
            Quality::Ultra => (1280, 720),
            q => (q.size().0 * 2, q.size().1 * 2),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Quality::Low => "LOW",
            Quality::Medium => "MEDIUM",
            Quality::High => "HIGH",
            Quality::Ultra => "ULTRA",
        }
    }
    fn next(self) -> Quality {
        match self {
            Quality::Low => Quality::Medium,
            Quality::Medium => Quality::High,
            Quality::High => Quality::Ultra,
            Quality::Ultra => Quality::Low,
        }
    }
    fn from_name(name: &str) -> Option<Quality> {
        [Quality::Low, Quality::Medium, Quality::High, Quality::Ultra].into_iter().find(|q| q.name() == name)
    }
}

struct Video {
    win: Window,
    screen: Renderer,
    scaled: Vec<u32>,
    quality: Quality,
}

impl Video {
    fn new(q: Quality) -> Result<Video, minifb::Error> {
        let (w, h) = q.size();
        let (ow, oh) = q.output();
        let options = WindowOptions { resize: true, scale: Scale::X1, scale_mode: ScaleMode::Stretch, ..WindowOptions::default() };
        let mut win = Window::new("Coast Drive", ow, oh, options)?;
        win.set_target_fps(if q == Quality::Low { 30 } else { 60 });
        Ok(Video { win, screen: Renderer::new(w, h), scaled: vec![0; ow * oh], quality: q })
    }

    /// Cambia solo la risoluzione di calcolo: la finestra resta la stessa.
    fn set_quality(&mut self, q: Quality) {
        let (w, h) = q.size();
        let (ow, oh) = q.output();
        self.quality = q;
        self.screen = Renderer::new(w, h);
        self.scaled = vec![0; ow * oh];
        self.win.set_target_fps(if q == Quality::Low { 30 } else { 60 });
    }

    /// In LOW i pixel sono ingranditi da minifb, altrimenti interpolati qui.
    fn show(&mut self) -> Result<(), minifb::Error> {
        let (w, h) = (self.screen.w, self.screen.h);
        let (ow, oh) = self.quality.output();
        match self.quality {
            Quality::Low => return self.win.update_with_buffer(&self.screen.buf, w, h),
            Quality::Ultra => upscale_4_3(&self.screen.buf, w, &mut self.scaled),
            _ => upscale(&self.screen.buf, w, &mut self.scaled),
        }
        self.win.update_with_buffer(&self.scaled, ow, oh)
    }
}

fn upscale(src: &[u32], w: usize, dst: &mut [u32]) {
    let avg = |a: u32, b: u32| ((a & 0xFEFEFE) >> 1) + ((b & 0xFEFEFE) >> 1);
    let h = src.len() / w;
    for y in 0..h {
        let row = &src[y * w..][..w];
        let next = &src[(y + 1).min(h - 1) * w..][..w];
        let (even, odd) = dst[y * w * 4..][..w * 4].split_at_mut(w * 2);
        for x in 0..w {
            let n = (x + 1).min(w - 1);
            let (a, b) = (row[x], avg(row[x], row[n]));
            even[x * 2] = a;
            even[x * 2 + 1] = b;
            odd[x * 2] = avg(a, next[x]);
            odd[x * 2 + 1] = avg(b, avg(next[x], next[n]));
        }
    }
}

fn main() -> Result<(), minifb::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    if has("--help") {
        println!("Opzioni: --low  --medium  --no-audio  --split  --manual  --unlock-all (solo test)");
        return Ok(());
    }
    let forced = [("--low", Quality::Low), ("--medium", Quality::Medium), ("--ultra", Quality::Ultra)].into_iter().find(|f| has(f.0)).map(|f| f.1);
    let mut split = has("--split");
    let mut auto = !has("--manual");
    let mut audio = if has("--no-audio") { None } else { audio::Audio::start() };

    let mut progress = Progress::load(has("--unlock-all"));
    // la riga di comando prevale sulla scelta salvata
    let mut quality = forced.or_else(|| progress.video().as_deref().and_then(Quality::from_name)).unwrap_or(Quality::High);
    let mut video = Video::new(quality)?;
    let mut state = GameState::Menu;
    let mut selected = 0;
    let mut start_level = 0;
    let mut runs: Vec<Run> = Vec::new();
    let mut difficulty = progress.difficulty();
    let mut demo = Run::new(true, 7, 0, Difficulty::Normal);
    let mut paused = false;
    let mut last = Instant::now();

    while video.win.is_open() {
        let dt = last.elapsed().as_secs_f32().min(0.05);
        last = Instant::now();
        let hit = |k| video.win.is_key_pressed(k, KeyRepeat::No);
        let down = |k| video.win.is_key_down(k);
        let (up, dn, enter, esc) = (hit(Key::Up), hit(Key::Down), hit(Key::Enter), hit(Key::Escape));
        let (restart, pause) = (hit(Key::R), hit(Key::P));
        let (lf, rt) = (hit(Key::Left), hit(Key::Right));
        let inputs = [
            Input { left: down(Key::Left), right: down(Key::Right), gas: down(Key::Up), brake: down(Key::Down), up: hit(Key::X), down: hit(Key::Z) },
            Input { left: down(Key::A), right: down(Key::D), gas: down(Key::W), brake: down(Key::S), up: hit(Key::E), down: hit(Key::Q) },
        ];
        let new_runs = |level, split, difficulty| -> Vec<Run> { (0..if split { 2 } else { 1 }).map(|i| Run::new(auto, 1234 + i, level, difficulty)).collect() };

        if state == GameState::Playing {
            if esc {
                state = GameState::Menu;
                selected = 0;
            } else if restart {
                let checkpoint = runs.first().map_or(0, |r| r.level / 5 * 5);
                start_level = start_level.max(checkpoint);
                runs = new_runs(start_level, split, difficulty);
                paused = false;
            } else if pause {
                paused = !paused;
            }
            if !paused {
                for (i, run) in runs.iter_mut().enumerate() {
                    let ev = run.update(inputs[i], dt);
                    if let Some(done) = run.completed.take() {
                        progress.complete(done);
                    }
                    if let Some(a) = &audio {
                        match ev {
                            Event::Crash => a.effect(1),
                            Event::Checkpoint => a.effect(2),
                            Event::None => {}
                        }
                    }
                }
            }
            let view_h = (video.screen.h / runs.len()) as i32;
            for (i, run) in runs.iter().enumerate() {
                video.screen.draw(run, i as i32 * view_h, view_h, i, true);
            }
            if paused {
                video.screen.pause();
            }
        } else {
            let onoff = |b: bool| if b { "SI" } else { "NO" };
            let entries: Vec<String> = match state {
                GameState::Levels => Vec::new(),
                GameState::Options => vec![
                    format!("AUDIO: {}", onoff(audio.is_some())),
                    format!("SPLIT 2P: {}", onoff(split)),
                    format!("VIDEO: {}", quality.name()),
                    format!("CAMBIO: {}", if auto { "AUTO" } else { "MANUALE" }),
                    format!("DIFFICOLTA: {}", difficulty.name()),
                    "INDIETRO".into(),
                ],
                _ => ["AVVIO", "LIVELLI", "OPZIONI", "ESCI"].map(String::from).to_vec(),
            };
            if state == GameState::Levels {
                // griglia: frecce orizzontali = tappa, verticali = settore
                let step = [(rt, 1), (lf, COUNT - 1), (dn, 5), (up, COUNT - 5)];
                selected = step.iter().filter(|s| s.0).fold(selected, |a, s| a + s.1) % COUNT;
            } else {
                let n = entries.len();
                selected = (selected + if dn { 1 } else { 0 } + if up { n - 1 } else { 0 }) % n;
            }
            if esc && state != GameState::Menu {
                state = GameState::Menu;
                selected = 0;
            } else if enter {
                match (state, selected) {
                    (GameState::Menu, 0) => {
                        start_level = progress.start_level();
                        runs = new_runs(start_level, split, difficulty);
                        state = GameState::Playing;
                        paused = false;
                    }
                    (GameState::Menu, 1) => { state = GameState::Levels; selected = 0; }
                    (GameState::Menu, 2) => { state = GameState::Options; selected = 0; }
                    (GameState::Menu, _) => break,
                    (GameState::Levels, i) if progress.can_play(i) => {
                        start_level = i;
                        runs = new_runs(i, split, difficulty);
                        demo = Run::new(true, 7, i, Difficulty::Normal);
                        state = GameState::Playing;
                        paused = false;
                    }
                    (GameState::Levels, _) => {} // tappa bloccata
                    (GameState::Options, 0) => {
                        audio = if audio.is_some() { None } else { audio::Audio::start() };
                    }
                    (GameState::Options, 1) => split = !split,
                    (GameState::Options, 2) => {
                        quality = quality.next();
                        video.set_quality(quality);
                        progress.set_video(quality.name());
                    }
                    (GameState::Options, 3) => auto = !auto,
                    (GameState::Options, 4) => {
                        difficulty = difficulty.next();
                        progress.set_difficulty(difficulty);
                    }
                    _ => { state = GameState::Menu; selected = 0; }
                }
            }
            // sfondo animato: un pilota automatico percorre la tappa
            demo.time = 99.0;
            let steer = Input { gas: demo.speed < 45.0, left: demo.x > 0.6, right: demo.x < -0.6, ..Input::default() };
            demo.update(steer, dt);
            if demo.over {
                demo = Run::new(true, 7, 0, Difficulty::Normal);
            }
            let h = video.screen.h as i32;
            video.screen.draw(&demo, 0, h, 0, false);
            if state == GameState::Levels {
                let status: Vec<u8> = (0..COUNT).map(|i| progress.status(i)).collect();
                video.screen.level_grid(&status, selected);
            } else {
                video.screen.menu(&entries, selected);
            }
        }
        if let Some(a) = &audio {
            let driving = state == GameState::Playing && !paused;
            let engine = runs.first().filter(|r| driving && !r.over);
            a.engine(engine.map_or(0.0, |r| 45.0 + r.rpm() * 150.0));
        }
        video.show()?;
    }
    Ok(())
}

/// Da 960x540 a 1280x720: ogni blocco 3x3 diventa 4x4, con i pixel intermedi mediati.
fn upscale_4_3(src: &[u32], w: usize, dst: &mut [u32]) {
    let avg = |a: u32, b: u32| ((a & 0xFEFEFE) >> 1) + ((b & 0xFEFEFE) >> 1);
    let dw = w / 3 * 4;
    for (rows, out) in src.chunks_exact(w * 3).zip(dst.chunks_exact_mut(dw * 4)) {
        let (first, rest) = out.split_at_mut(dw);
        let (second, rest) = rest.split_at_mut(dw);
        let (third, fourth) = rest.split_at_mut(dw);
        for (line, target) in [(0, &mut *first), (1, &mut *third), (2, &mut *fourth)] {
            for (s, d) in rows[line * w..][..w].chunks_exact(3).zip(target.chunks_exact_mut(4)) {
                d.copy_from_slice(&[s[0], avg(s[0], s[1]), avg(s[1], s[2]), s[2]]);
            }
        }
        // le righe intermedie: seconda = media(1a, riga 1), terza = media(riga 1, riga 2)
        for x in 0..dw {
            let middle = third[x];
            second[x] = avg(first[x], middle);
            third[x] = avg(middle, fourth[x]);
        }
    }
}
