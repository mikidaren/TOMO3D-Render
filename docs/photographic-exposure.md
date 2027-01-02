# Still 摄影曝光实验

Refs #1, #13, #15
Refs #30

P0 · 04 第一项，基线 e19572b。限候选 Rust Still，原版归档、宿主和显示曲线不变。只验证曝光数学，不提前验收 #4。复用原版线性辐射累积、去噪、雾、显示变换与 WASM 绑定。无新依赖。

## 相机约定

参考 [Godot 4.4.1-stable 的 CameraAttributesPhysical::calculate_exposure_normalization](https://github.com/godotengine/godot/blob/4.4.1-stable/scene/resources/camera_attributes.cpp)。其物理相机用光圈平方、快门倒数和感光度归一化亮度。独立 Rust 实现数学关系，未复制 C++。Godot 使用快门倒数，这里的参数为秒。

- `set_photographic_exposure(f_number, seconds, iso)` 接受有限正数。EV100 = log₂(N² × 100 / (t × ISO))。取 EV100 13 为相对零点，f/8、1/128 秒、ISO 100 对应增益 1。相对归一时常数 1.2 抵消。旧光源和天空尚未标定为绝对亮度，零点是实验选择。
- 增益 = 2^(13 − EV100)，用 f64 比值直接计算并缓存。转换到 f32 后若溢出、下溢为零或非正规数，或增益超过 √(f32::MAX / 4) / 8，返回 false，保留上次设置。此上限为旧显示曲线的二次项预留解码天空峰值 8 的空间，不保证任意强度发光面与白平衡组合都不会溢出。调用 `photographic_ev100()` 读取当前 EV100，原模式返回 None。
- 摄影设置覆盖旧帧增益 params[19]，不叠乘。线性像素和雾天空共用该增益，保留原有显示编码位置。切换相机保留设置，`clear_photographic_exposure()` 恢复最近帧的增益。光圈只参与测光，不改 params[23] 的散焦半径。未模拟快门运动模糊、ISO 噪声或镜头透过率。

## 验证

依 .github/workflows/glass.yml 组装只读归档的候选副本，在副本运行
`cargo test --locked --release exposure::tests -- --nocapture --test-threads=1`。
固定 identity 相机、8×8、16 spp、黑天空。自发光面三个通道分别探测 0.01、0.18、4.0 的线性输入。对照等效档位和旧帧相同增益，验证暗部、灰值及 HDR 在显示变换前只缩放一次。另测错误输入、换帧、雾、关闭后字节一致。Release 同增益反序两轮，每轮 64 帧。微基准不代表真实建筑或 GPU，亦不替代实体灰卡实拍或宿主验收。

## Godot 4.4.1-stable [LICENSE.txt](https://github.com/godotengine/godot/blob/4.4.1-stable/LICENSE.txt)

```text
Copyright (c) 2014-present Godot Engine contributors (see AUTHORS.md).
Copyright (c) 2007-2014 Juan Linietsky, Ariel Manzur.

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
