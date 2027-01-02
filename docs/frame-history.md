# Renderer 颜色累积与反射历史

Refs #1, #13, #15
Refs #30

P1 · 06，基线 3d08706，候选 GPU 覆盖层。TOMO3D d3e05ed 的 studio.ts 在运动切换、尺寸变化和 dirty 时从 1 开始请求 1/n。保留这套正常权重。直接调用 Renderer 时若场景已变却沿用 1/4，旧颜色会占 75%。新建纹理从黑色开始也会让第一帧只剩 25% 亮度。这是直接调用反例，未观察到原桌面宿主普遍发生该错误。

## 方法与范围

- [FidelityFX SSSR 的 FFX_SSSR_ValidateHit](https://github.com/GPUOpen-Effects/FidelityFX-SSSR/blob/34dcacd1feefcfab2855b82e76c7d711f2020a75/ffx-sssr/ffx_sssr.h) 在视锥外、背景、自交及背面不接受屏幕命中，边缘按置信度淡出。需要屏幕深度、法向及坐标重建。
- [FidelityFX Denoiser 的反射重投影](https://github.com/GPUOpen-Effects/FidelityFX-Denoiser/blob/d7dfecbabe7b9523b14e7b067216e06b86e8d189/ffx-reflection-dnsr/ffx_denoiser_reflections_reproject.h) 通过历史深度、法向及当前表面判别新显露区域。保留历史可降低噪声，误用会产生残影。
- 当前 WGSL 使用体素格反射与剩余天空贡献，只有颜色平均纹理。沿用现有绑定，在 Rust 用帧级有效性控制颜色混合，不移植 HLSL 或新增纹理。尚无逐像素反射重投影或屏幕空间反射。全帧失效会丢弃未变化区域的收敛结果。

运动帧和运动后首个静帧、尺寸重建、场景上传或补丁、环境、材质、灯具、调色、阴影分辨率变化均要求全权刷新。稳定的曝光、太阳方向、背景可见性、单位和样式组成比较项。视图矩阵与眼位可能包含亚像素或景深抖动，不按矩阵全等判定。同尺寸静态相机切换仍由调用者指定权重 1。重复提交相同资源也会清空历史。

若失效时仍请求旧权重，内部从 1、1/2、1/3 重新计数，直到调用者显式重启。只在提交并呈现后推进。原 options.w 保留探针旋转，使用原统一缓冲区末尾空闲的 presentation.w 存放实际混合权重。与 metres 合并写入，不改变 288 字节布局。必须成套使用候选 lib.rs、gpu.rs 和 scene.wgsl。回滚用不含候选覆盖的独立原版目录。

## 验证

依照 .github/workflows/glass.yml 在副本叠加候选并运行
`cargo test --locked --release accumulation::tests -- --nocapture`。
8×8 固定输入、旧色 3 帧、新色 16 帧，按相同权重对照历史颜色误差。另测静止、自定义权重、失败未提交与显式重置。数值测试是 CPU 混合模拟，WGSL 验证与 WASM 编译不能代替实际 GPU 帧时。未改宿主，未运行 Three.js。

## 上述两个固定版本头文件的 MIT 声明

```text
Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.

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
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```
