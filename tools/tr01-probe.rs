fn main() {
    let full = include_bytes!("full");
    let (id, frame) = Frame::read(full).unwrap();
    assert_eq!(id, 70);
    assert!(frame.denoise && frame.transparent);
    assert_eq!((frame.spp, frame.stride, frame.stroke), (16, 1, 0.));
    assert_eq!((frame.params.len(), frame.grading.len()), (30, 9));
    assert_eq!(frame.lights, [5.]);
    assert_eq!(frame.sky, [1, 2, 3, 4]);
    let s = frame.snapshot.unwrap();
    assert_eq!(s.base, 9);
    assert_eq!(s.vertices, [-1., 0., 2.]);
    assert_eq!(s.placements, [10.]);
    assert_eq!(s.tiles, [20.]);
    assert_eq!(s.emission, [30.]);
    assert_eq!(s.atlas, [7, 8]);
    assert_eq!(s.layers, [42]);
    assert_eq!(s.settings, [0.5]);
    let (id, guides) = Frame::read(include_bytes!("reuse")).unwrap();
    assert_eq!(id, 71);
    assert!(guides.snapshot.is_none() && guides.sky.is_empty());
    assert_eq!(guides.labels, [0x123456]);
    assert_eq!(guides.segments, [1., 2., 3.]);
    assert_eq!((guides.far, guides.stroke, guides.spp), (300., 1., 0));
    for len in 0..full.len() {
        assert!(Frame::read(&full[..len]).is_err());
    }
    let mut bad = full.to_vec();
    bad.push(0);
    assert!(Frame::read(&bad).is_err());
    bad.pop();
    bad[0] = 0;
    assert!(Frame::read(&bad).is_err());
    assert!(Frame::read(include_bytes!("outside")).is_err());
    println!("TR01 full and reuse OK, {} truncated packets, bad header, trailing data and invalid region rejected", full.len());
}
