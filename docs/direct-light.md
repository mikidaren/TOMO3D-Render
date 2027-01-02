# 候选 Still 的不透明直射响应

Refs #1, #15, #13
Refs #30

P0 · 01。基线 4f5fe66，原版归档 d3e05ed 不变。沿用现有 glam、Still、光源采样、阴影和随机序列。原路径的太阳高光有 16 上限，灯具另用幂函数。法向白金属粗糙度 0.25 时，单位入射下两者分别为 16 和 4，统一路径为 64。亮点可能饱和。

参考 [Bevy v0.16.1 的 pbr_lighting.wgsl](https://github.com/bevyengine/bevy/blob/v0.16.1/crates/bevy_pbr/src/render/pbr_lighting.wgsl) 中 D_GGX、V_SmithGGXCorrelated、F_Schlick_vec 的数学方法。该文件也引述 Filament 设计文档。独立 Rust 实现，没有引入 WGSL、外部代码、资产或新依赖。下附该版本 [MIT 许可](https://github.com/bevyengine/bevy/blob/v0.16.1/LICENSE-MIT)。

对两类光源使用同一半向量和相关 Smith 遮蔽，每次多算两个平方根。沿用旧的漫白强度尺度，返回 π × BRDF × 入射余弦，不能直接解释为 SI 光度标定。粗糙度下限 0.08。介质漫反射先后乘入射和出射透过率，避免只按半向量折减导致掠射增能。单次散射不补偿多次反射，掠射可能偏暗。未改玻璃、间接路径采样或显示变换。

原生与 WASM 的 Still 默认关闭。调用 `set_unified_direct(true)` 后跨 `set_frame` 保留，灯具仍按原协议重新上传。传 false 回滚。未接宿主，未完成 #4 或 #5 的阶段验收。

依照 .github/workflows/glass.yml 在原版 crate 副本覆盖 candidate 后运行
`cargo test --locked --release direct::tests -- --nocapture --test-threads=1`。
固定 identity、8×8、16 spp、黑天空、同种子与曝光，对比变化字节、关闭后逐字节回滚及两轮反序计时。另以相同太阳采样方向构造单位距离灯具比较线性结果。白炉采用 256×256 半球中点积分，只覆盖粗糙度 0.5 和 1，尖峰另作解析检查。微基准不能外推至真实建筑或 GPU。

## Bevy v0.16.1 LICENSE-MIT

```text
MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
