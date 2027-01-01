//! In an isolated staged crate, copy this file into tests/ and run:
//! cargo test --release --locked --test bvh_compare -- --nocapture
#![cfg(not(target_arch = "wasm32"))]
#[path = "architecture/scenes.rs"]
mod scenes;
use scenes::*;
use std::{sync::atomic::AtomicBool, time::Instant};
use tomo_render_gpu::trace::{parallel::{workers, Pass}, Still};

fn measure(model: &Model, binned: bool) -> (u128, u128, Vec<u8>) {
    let start = Instant::now();
    let still = if binned {
        let mut s = Still::placed_binned(&model.vertices, model.sky.clone(), 1,
            &model.camera, &model.placements);
        s.set_fixtures(&model.fixtures);
        s.textures(model.tiles.clone(), model.atlas.clone(), 0);
        s
    } else { model.still() };
    let setup = start.elapsed().as_micros();
    let mut frame = vec![0; 4 * WIDTH * HEIGHT];
    let start = Instant::now();
    assert!(still.render_strips(Pass::Color { spp: 16, denoise: true },
        workers(), &AtomicBool::new(false), |s| {
            let offset = s.first * WIDTH * 4;
            frame[offset..offset + s.bytes.len()].copy_from_slice(&s.bytes);
        }));
    (setup, start.elapsed().as_micros(), frame)
}

#[test]
fn compare() {
    println!("case,round,binned,build_us,render_us,changed_bytes,peak_delta");
    for name in CASES {
        let m = scene(name);
        let reference = measure(&m, false).2;
        let trial = measure(&m, true).2;
        for round in 0..5 {
            for binned in [round % 2 == 0, round % 2 != 0] {
                let (setup, render, pixels) = measure(&m, binned);
                assert!(pixels == *(if binned { &trial } else { &reference }));
                let mut changed = 0;
                let mut peak = 0;
                for (&a, &b) in pixels.iter().zip(&reference) {
                    changed += usize::from(a != b);
                    peak = peak.max(a.abs_diff(b));
                }
                println!("{name},{round},{binned},{setup},{render},{changed},{peak}");
            }
        }
    }
}
