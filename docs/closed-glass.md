# Closed glass absorption

Modified 2027-01-02 from [TOMO3D](https://github.com/mikidaren/TOMO3D/blob/d3e05ed3216004794af47b2a43d04596b2a7e210/crates/tomo-render-gpu/src/trace/mod.rs), AGPL-3.0-only. The candidate directory is an overlay for tools/stage-render.mjs. Omit the overlay to restore the original.

Call `Still::set_glass_absorption(&[0., 1., 2.])` before sampling to select RGB extinction coefficients in inverse metres for all transparent panes. Use a fresh accumulation after changing coefficients. Empty input restores legacy tint. Invalid values return false without changing the current mode. Camera updates retain the selection.

Use a camera outside closed, consistently oriented, non-overlapping panes with a positive metres-per-unit scale. No nested media. The camera path uses Beer–Lambert attenuation along each interior segment. Direct shadows approximate a parallel slab with a straight connection, refracted path length and two Fresnel interfaces. Transparent background compositing retains scalar alpha and cannot recolor replacement backgrounds. No GPU shader or host UI integration yet.

All three coefficients set to zero still enable physical glass. The optical mode uses the unpolarized Fresnel power reflectance at smooth interfaces (air 1.0, glass 1.5). Camera paths may reflect internally. Direct shadow connections exclude internally reflected paths. At 60° incidence, two clear interfaces transmit 0.82958084 directly. Empty coefficients restore the legacy Schlick approximation and tint.

## Calibrate from a reference thickness

`Still::set_glass_transmittance(&[1.0, 0.81, 0.49], 0.006)` describes **internal**, linear RGB transmittance for a 6 mm path. Use metres even if model coordinates use millimetres. These values illustrate the interface, not a measured product. Do not enter sRGB, total glazing transmittance including reflection, or a single visible-light transmission rating as an RGB measurement.

The existing absorption path uses the per-channel coefficient −ln(T)/d. At 3 mm the example transmits [1, 0.9, 0.7] internally. At 12 mm it transmits [1, 0.6561, 0.2401]. Surface reflection is evaluated separately. Changing cameras preserves the mode. Invalid inputs preserve the previous coefficients. Supply three channels in (0, 1] and a positive finite path length. Exact zero would require infinite absorption. Restore the original tint via `set_glass_absorption(&[])`. This is a Rust/WASM API only, with one medium shared by the scene.

The conversion follows the material density method in [Yocto/Scene](https://github.com/xelatihy/yocto-gl/blob/7e35c631b5ee29f1a7ee1010c5dcf0879aa3dcf3/libs/yocto/yocto_scene.cpp). TOMO uses its existing Rust absorption path, explicit validation instead of clamping, and no Yocto runtime. Source notice follows.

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
