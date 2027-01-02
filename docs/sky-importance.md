# Still 漫反射的环境方向采样

Refs #1, #13, #15
Refs #30

基于 72c7f76 的 P0 · 02。参考 Yocto/GL 在 [yocto_trace.cpp](https://github.com/xelatihy/yocto-gl/blob/7e35c631b5ee29f1a7ee1010c5dcf0879aa3dcf3/libs/yocto/yocto_trace.cpp) 的环境贴图累积权重与 [yocto_sampling.h](https://github.com/xelatihy/yocto-gl/blob/7e35c631b5ee29f1a7ee1010c5dcf0879aa3dcf3/libs/yocto/yocto_sampling.h) 的上界反查。两个文件的 MIT 声明见下。只学习方法，在现有 Rust Still、glam 与 Sampler 上实现，无 C++ 或资产移入。

Yocto/Trace 用最大分量乘行中心正弦、采样格中心。这里沿用 Still 的 Z 向上、横向周期、纵向夹边与 8(c/255)² 线性解码。按两轴 1:6:1 估计双线性插值后的格均亮度，乘精确立体角 Δφ Δz 后建 f64 累积分布。格内均匀抽经度和 z。采样表只决定方向概率，求值仍用原双线性天空。

调用 `set_sky_importance(true)` 后，已选择的漫反射分支只延续一条路径。余弦和环境各占一半，权重为余弦密度除以混合密度，作用于后续所有贡献。背面零贡献，保留已积累直射。不新增天空直射项，不改变镜面、玻璃或灯具采样。尚无全 BSDF 与多光源 MIS。

默认或传 false 回滚。常量及全黑输入保留原序列。同宽空天空重用表，换图重建。时间 O(宽×高)，每格 8 字节另加行边界，4096×2048 约 64 MiB。反查为对数时间，遮挡多或亮窗在背面时可能更慢且噪声更高。当前仅针对已有编码，未增加浮点 HDR 文件加载。

按 .github/workflows/glass.yml 装配候选，运行
`cargo test --locked --release sky::tests -- --nocapture --test-threads=1`。
固定 16×8 天空、单格亮窗，32 个种子各 4096 抽样。将单次漫反射均值与双线性亮窗的解析积分比较，并记录方差和耗时。另以 identity、8×8、16 spp 检查实际帧复用和回滚。同预算抽样计时不含建表，不能外推为整帧加速。

## P0 · 03 混合权重的路径回归

沿用上文固定版本 Yocto/Trace 的单样本混合密度思路，限 #32 已有的漫反射与天空两种提议。分别测试光线逃逸和二次命中，不新增光源项。尚未覆盖完整镜面 BSDF 与面光源 MIS。

运行 `cargo test --locked --release mixture_tracks_visible -- --nocapture --test-threads=1`。原点沿 +Z 观察 z=1 的灰板，关闭太阳。粗糙度为 1 时两种旧反弹都服从余弦分布，法向平均增益为 0.04 + 0.96 × 0.8。无遮挡时乘单亮窗的解析积分。遮挡时在 z=−1 加入仅覆盖负 X 方向的单位自发光黑金属板，整扇亮窗被挡，应只计二次命中，目标约 0.404。有限板的余弦尾部缺失上界 0.000031。每组 32 个种子，每种子 4096 条路径，终止样本计入分母。记录均值、方差和运行时间，报告遮挡导致的退化。

### 像素内的遮挡反馈

#33 发现窗口被完全遮住时固定混合的方差增加约 69%。在 #32 的天空采样开启时额外调用 `set_adaptive_sky(true)` 可启用实验。只看同一像素主表面漫反射的前三次环境提议。三次均朝背面或命中不透明表面时，后续首跳回到纯余弦。逃逸或碰到透明面后保持混合。第三次仍用原混合权重。无额外探测光线，不共享跨像素、跨带或跨相机的状态。设为 false 恢复固定混合。两种功能默认均关闭。

上面的完整路径测试增加半遮挡与第三条采样策略。将阻挡板边缘旋转到亮窗中心线，按对称性保留一半亮窗积分。记录每组 32 个种子中有多少触发回退。帧测试在 16 spp 下另验分带和重复渲染。早期样本可能集中在遮挡边缘，回退后仍能采到亮窗但可能增噪。比较的是等初始路径数，后续实际追踪射线数量可不同。

## Yocto/GL MIT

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
