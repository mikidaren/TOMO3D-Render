// Test-only child module of trace::bvh in the isolated candidate build.
// NanoRT comparison rationale and MIT notice in docs/bvh-sah.md.
use super::{Scene, Vec3};
use glam::Mat4;
use std::{hint::black_box, mem::size_of, time::Instant};

mod scenes;
use scenes::{scene, CASES, HEIGHT, WIDTH};

fn storage(s: &Scene) -> (usize, usize, usize) {
    let mut nodes = s.nodes.len();
    let mut leaves = s.nodes.iter().filter(|n| n.count != 0).count();
    let mut bytes = s.nodes.capacity() * size_of::<super::Node>()
        + s.faces.capacity() * size_of::<super::Triangle>()
        + s.groups.capacity() * size_of::<(Scene, Vec<Mat4>)>();
    for (child, transforms) in &s.groups {
        let (n, l, b) = storage(child);
        nodes += n;
        leaves += l;
        bytes += b + transforms.capacity() * size_of::<Mat4>();
    }
    (nodes, leaves, bytes)
}

fn primary(camera: &[f32]) -> Vec<(Vec3, Vec3)> {
    let inv = Mat4::from_cols_slice(&camera[..16]);
    let mut rays = Vec::with_capacity(WIDTH * HEIGHT);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let clip = Vec3::new(
                2. * (x as f32 + 0.5) / WIDTH as f32 - 1.,
                1. - 2. * (y as f32 + 0.5) / HEIGHT as f32,
                0.,
            );
            let origin = inv.project_point3(clip);
            let dir = (inv.project_point3(clip + 0.5 * Vec3::Z) - origin).normalize();
            rays.push((origin, dir));
        }
    }
    rays
}

#[test]
fn primary_cost() {
    println!("case,round,binned,build_ns,cast_ns,nodes,leaves,capacity_bytes,hits,face_changes,peak_distance");
    for name in CASES {
        let m = scene(name);
        let rays = primary(&m.camera);
        let mut hits = Vec::with_capacity(rays.len());
        let mut reference = Vec::new();
        let mut trial = Vec::new();
        for round in 0..=5 {
            for binned in [round % 2 == 1, round % 2 == 0] {
                let start = Instant::now();
                let s = Scene::placed_with_bins(&m.vertices, &m.placements, binned);
                let build = start.elapsed().as_nanos();
                let (nodes, leaves, bytes) = storage(&s);
                assert_eq!(s.source_faces(), m.vertices.len() / 36);
                hits.clear();
                let start = Instant::now();
                for &(origin, dir) in &rays {
                    hits.push(s.cast(origin, dir).map(|h| (h.face.index, h.distance)));
                }
                black_box(&hits);
                let cast = start.elapsed().as_nanos();
                if round == 0 {
                    if binned {
                        trial.clone_from(&hits);
                    } else {
                        reference.clone_from(&hits);
                    }
                    continue;
                }
                assert_eq!(&hits, if binned { &trial } else { &reference });
                let (mut count, mut changed, mut peak) = (0, 0, 0_f32);
                for (pixel, (&a, &b)) in reference.iter().zip(&hits).enumerate() {
                    match (a, b) {
                        (Some((i, x)), Some((j, y))) => {
                            assert!(x.is_finite() && y.is_finite());
                            count += 1;
                            changed += usize::from(i != j);
                            peak = peak.max((x - y).abs());
                        }
                        (None, None) => {}
                        _ => panic!("{name} primary visibility changed at {pixel}"),
                    }
                }
                assert!(count > 0);
                println!("{name},{round},{binned},{build},{cast},{nodes},{leaves},{bytes},{count},{changed},{peak}");
            }
        }
    }
}
