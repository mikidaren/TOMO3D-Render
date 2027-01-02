# Optional binned BVH

Use `Still::placed_binned` or its WASM equivalent for opt-in testing. The default `placed` still uses median splits. Construction of each local tree uses 12 bins on each axis for nodes with at least 64 triangles. A prefix and suffix sweep estimates traversal cost from bounding surface areas weighted by primitive counts. Each child gets at least floor(n/8) faces. If all centroids collapse or no finite eligible cost is available, use the existing median split.

The tree changes traversal order. Coplanar or coincident hits can select a different first face. This is **not** a bit-identical substitute. The geometry, transforms, direct triangle intersection, face indices and mask tests are unchanged. No automatic selection or host change.

## Reproduce

From the Render repository, use the staged candidate described in [migration](../MIGRATION.md). Copy benchmarks/bvh_compare.rs into the staged crate's tests directory, alongside architecture.rs. Run `cargo test --release --locked --test bvh_compare -- --nocapture` from that crate with its own target directory. Six existing fixtures use 192×128, 16 samples per pixel and denoising. Each method warms up once, then runs five times in alternating order. Times are microseconds. Check the changed byte count and maximum absolute delta against the median-split frame as well as speed. The test checks repeatability for each method, not equality between methods.

## Isolating traversal from shading

[CPU workflow](../.github/workflows/bvh.yml) stages the existing candidate outside the checkout. Run its shell step with GITHUB_WORKSPACE set to the checkout and RUNNER_TEMP to a fresh temporary directory. Only the temporary copy includes the private [probe](../benchmarks/bvh_primary.rs) and redirects the scene fixture import to the same crate. No shipped APIs change.

NanoRT's BVHBuildStatistics and Traverse separate build statistics from closest-hit queries. We reuse the Rust stackless traversal and collect statistics after construction, outside both timers. No C++ code copied. Source and MIT text below. For each fixed camera the isolated pass fires 192×128 pixel-centre guide rays without material masks. It times Scene construction and closest hits including output writes separately in nanoseconds. Each path warms once, then runs five alternating pairs. A visibility mismatch fails. Face identity changes and peak distance error are reported even for ties. The companion full-frame test retains 16 spp and denoising and reports microseconds.

Capacity bytes cover CPU vector allocations for nodes, triangles, instance groups and inverse transforms, counting shared trees once. They exclude allocator overhead, temporary build storage, GPU memory and all other render resources. Neither measurement changes the default builder.

## Local measurements

Windows, Rust release build, 31 workers, base a8caa1d. The [60 measured runs](../benchmarks/bvh-windows.csv) include both methods. The median of the six summed render times per round fell from 2945601 to 2590150 microseconds. Setup excludes rendering. The museum regressed, so this is an experimental choice. These numbers are not a general speed guarantee. The optional path is not a GPU benchmark.

| Scene | Build median / binned (µs) | Render median / binned (µs) | Changed bytes | Peak |
|---|---:|---:|---:|---:|
| museum | 55 / 69 | 146392 / 169945 | 0 | 0 |
| living | 97 / 116 | 333282 / 309703 | 0 | 0 |
| curtain | 98 / 127 | 554312 / 462056 | 9 | 1 |
| night | 99 / 126 | 865734 / 644268 | 17 | 1 |
| garden | 362 / 323 | 120382 / 119857 | 0 | 0 |
| district | 47 / 48 | 925274 / 896975 | 0 | 0 |

Default output still matched the six pre-change references exactly. WASM in Node reproduced each method's respective native frames. An exploratory alternative with 128-face threshold and a different equal-depth rule changed channels by up to 64 and was discarded. The optional path retains first-hit tie behavior, with no preference for lower face indices.

## Translation-only instance runs

The [Yocto/Bvh instance loop](https://github.com/xelatihy/yocto-gl/blob/7e35c631b5ee29f1a7ee1010c5dcf0879aa3dcf3/libs/yocto/yocto_bvh.cpp) maps a ray through the inverse instance frame before querying a shared shape. TOMO already caches inverse matrices. On the optional binned path, a run whose inverse matrices are all finite pure translations needs only an origin offset. Direction, ray parameter, ordering, normal handling and material masks retain their existing semantics. A single non-translation keeps the entire run on the general path. No C++ copied. Cost is a one-time matrix check and a flag per tree. The default builder remains the control.

Use the CPU workflow above. The district fixture has 110 translations and 24 local faces, below the 64-face split threshold. The two paths therefore use the same partition in this fixture. Other scenes may also differ in partition and cannot isolate translation cost. CPU times include neither upload nor GPU work.

Yocto/Bvh header notice

```text
Copyright (c) 2016 -- 2022 Fabio Pellacini

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Source and license

The approach follows the [NanoRT binned SAH sweep](https://github.com/lighttransport/nanort/blob/cdf474ae9176b87a9334c858bb06c9e028ed0e0d/nanort.h). TOMO uses its own Rust implementation and reuses its existing in-place selection and stackless traversal. No C++ runtime is required.

```text
The MIT License (MIT)

Copyright (c) 2015 - Present: Light Transport Entertainment Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```
