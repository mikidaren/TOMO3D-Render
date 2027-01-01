# Closed glass absorption

Modified 2027-01-02 from [TOMO3D](https://github.com/mikidaren/TOMO3D/blob/d3e05ed3216004794af47b2a43d04596b2a7e210/crates/tomo-render-gpu/src/trace/mod.rs), AGPL-3.0-only. The candidate directory is an overlay for tools/stage-render.mjs. Omit the overlay to restore the original.

Call `Still::set_glass_absorption(&[0., 1., 2.])` before sampling to select RGB extinction coefficients in inverse metres for all transparent panes. Use a fresh accumulation after changing coefficients. Empty input restores legacy tint. Invalid values return false without changing the current mode. Camera updates retain the selection.

Use a camera outside closed, consistently oriented, non-overlapping panes with a positive metres-per-unit scale. No nested media. The camera path uses Beer–Lambert attenuation along each interior segment. Direct shadows approximate a parallel slab with a straight connection, refracted path length and two Fresnel interfaces. Transparent background compositing retains scalar alpha and cannot recolor replacement backgrounds. No GPU shader or host UI integration yet.

All three coefficients set to zero still enable physical glass. The optical mode uses the unpolarized Fresnel power reflectance at smooth interfaces (air 1.0, glass 1.5). Camera paths may reflect internally. Direct shadow connections exclude internally reflected paths. At 60° incidence, two clear interfaces transmit 0.82958084 directly. Empty coefficients restore the legacy Schlick approximation and tint.
