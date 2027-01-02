//! Compare the pinned source and reviewed default with today's candidate.
//! The original has known light transport differences (docs/STILL-REGRESSION.md).
use std::{env, fs, path::PathBuf};

fn delta(a: &[u8], b: &[u8]) -> (usize, u8) {
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len() % 4, 0);
    let mut changed = 0;
    let mut peak = 0;
    for (x, y) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        if x != y {
            changed += 1;
            for (u, v) in x.iter().zip(y) {
                peak = peak.max(u.abs_diff(*v));
            }
        }
    }
    (changed, peak)
}

fn main() {
    let root = PathBuf::from(env::args_os().nth(1).expect("frame root"));
    let mut drift = false;
    println!("scene,reference,changed_pixels,peak_rgba8");
    for name in ["museum", "living", "curtain", "night", "garden", "district"] {
        let read = |dir: &str, file: &str| {
            let path = root.join(dir).join(name).join(file);
            fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        };
        let current = read("frames", "native.rgba");
        assert_eq!(current.len(), 192 * 128 * 4);
        for dir in ["original-frames", "reviewed-frames"] {
            for file in ["geometry", "placements", "camera", "fixtures", "tiles", "sky", "atlas"] {
                assert!(read(dir, file) == read("frames", file), "{name} {dir} {file}");
            }
            let (pixels, peak) = delta(&read(dir, "native.rgba"), &current);
            println!("{name},{dir},{pixels},{peak}");
            drift |= dir == "reviewed-frames" && pixels != 0;
        }
    }
    assert!(!drift, "default pixels changed since reviewed candidate 1a87760");
}

#[test]
fn count_pixels_once_including_alpha() {
    let a = [0, 0, 255, 255, 0, 0, 0, 255];
    assert_eq!(delta(&a, &a), (0, 0));
    assert_eq!(delta(&a, &[1, 1, 255, 255, 0, 0, 0, 255]), (1, 1));
    assert_eq!(delta(&a, &[1, 1, 255, 255, 0, 0, 0, 0]), (2, 255));
}

#[test]
#[should_panic]
fn no_silent_truncation() {
    delta(&[0; 8], &[0; 4]);
}
