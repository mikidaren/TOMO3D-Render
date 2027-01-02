# TOMO Render 路线图

[R0 主线 #1](https://github.com/mikidaren/TOMO3D-Render/issues/1) 负责立项与接力。R1 起按前置任务的实际合入和独立验收推进。职责为路径所有权，不代表已经派工。阶段编号表示交付次序，#8 可在 #5 后与 #6 并行。

| 任务 | 阶段 | 负责人 | 前置 | 主路径 | 成果 |
|---|---|---|---|---|---|
| [#2](https://github.com/mikidaren/TOMO3D-Render/issues/2) 冻结宿主边界与渲染快照 | [R1](https://github.com/mikidaren/TOMO3D-Render/milestone/1) | A1 | 无 | `contracts/` | 从同一授权场景导出两次，稳定关联对象、面、材质与相机。验证 Z-up → Y-up 仅一次，读回包围盒误差 ≤1 mm。 |
| [#3](https://github.com/mikidaren/TOMO3D-Render/issues/3) 固定三镜与后端对照基线 | [R1](https://github.com/mikidaren/TOMO3D-Render/milestone/1) | A6 | #2 | `benchmarks/` | 记录三镜、输入摘要、场景变体、分辨率与光照。分别跑 Showcase 现状、同资产改进路径和现有 GPU 路径，写决策记录。 |
| [#4](https://github.com/mikidaren/TOMO3D-Render/issues/4) 摄影机、曝光与色彩管理 | [R2](https://github.com/mikidaren/TOMO3D-Render/milestone/2) | A2 | #3 | `crates/camera/` | 同一构图保存重开，移轴校正垂线，输出灰卡、亮部、暗部和线性 HDR。 |
| [#5](https://github.com/mikidaren/TOMO3D-Render/issues/5) 太阳、天空、人工灯与间接光 | [R2](https://github.com/mikidaren/TOMO3D-Render/milestone/2) | A2 | #4 | `crates/lighting/` | 正午、阴天、蓝调时刻输出直射、间接、阴影和合成通道。檐下、柱脚、室内外都能独立检查。 |
| [#6](https://github.com/mikidaren/TOMO3D-Render/issues/6) 分层幕墙玻璃与透射验证 | [R3](https://github.com/mikidaren/TOMO3D-Render/milestone/3) | A3 | #5 | `crates/materials/` | 验证法向、斜视、掠射和双层幕墙。独立输出环境反射、玻璃本体参数、透射、吸收及合成。 |
| [#7](https://github.com/mikidaren/TOMO3D-Render/issues/7) TOMO 建筑材质库与宿主映射 | [R3](https://github.com/mikidaren/TOMO3D-Render/milestone/3) | A3 | #6 | `catalog/materials/` | 交付玻璃、铝、混凝土、石材、木、陶板、沥青、水各一项授权样本，提供真实尺度与昼夜球样和墙样。 |
| [#8](https://github.com/mikidaren/TOMO3D-Render/issues/8) 黑色半透明城市与近景资产 | [R4](https://github.com/mikidaren/TOMO3D-Render/milestone/4) | A4 | #5 | `catalog/environment/` | 仅以半透明黑玻璃体块表达城市。近景树木、行人和家具提供尺度与 LOD，记录来源、预算和再分发范围。 |
| [#9](https://github.com/mikidaren/TOMO3D-Render/issues/9) 天气、时段与环境联动 | [R4](https://github.com/mikidaren/TOMO3D-Render/milestone/4) | A4 | #7、#8 | `crates/environment/` | 在同一街景切换晴、阴、金色、蓝调、雨后、雪和夜景。至少联动天空、灯光、地表与反射。 |
| [#10](https://github.com/mikidaren/TOMO3D-Render/issues/10) 分级烘焙与增量发布 | [R5](https://github.com/mikidaren/TOMO3D-Render/milestone/5) | A5 | #9 | `crates/bake/` | 提供快速预览和高质量离线预计算。修改材质与日照后按依赖重建，记录首屏和后续字节。 |
| [#11](https://github.com/mikidaren/TOMO3D-Render/issues/11) 跨宿主接入与旧路径回滚 | [R5](https://github.com/mikidaren/TOMO3D-Render/milestone/5) | A5 | #10 | `adapters/` | 提供桌面和 Web 适配，TOMOAI 只经宿主提交参数建议。离线子路径可运行，锁 B 的设备仅支持 A 时不加载大场景。 |
| [#12](https://github.com/mikidaren/TOMO3D-Render/issues/12) 威利斯三镜盲评与真机验收 | [R6](https://github.com/mikidaren/TOMO3D-Render/milestone/6) | A6 | #11 | `benchmarks/` | 按固定摄影参数独立比较天际线、街道仰视、门厅穿行。提交审片表、路径录屏、真机性能和失败分母。 |

每项反例见对应 Issue。主 DOT 以 [验收协议](docs/ACCEPTANCE.md) 与独立证据更新[状态](docs/STATUS.md)。涉及跨仓的结果要列出各自的提交。缺一端保留未通过。

## 当前重点

学习与实验统一引用 [#30](https://github.com/mikidaren/TOMO3D-Render/pull/30)，后续 PR 正文直接写 `Refs #30`。沿 #15 在候选 Rust 内核中推进。下表给出学习与实验顺序，原里程碑的前置条件和验收规则继续生效。先复用已迁入模块和锁定依赖，缺口优先查 MIT 实现。只在隔离构建中对照，不改原宿主。模型仅作回归输入。

| 优先级 | 模块与参考实现 | 最小交付与反例 |
|---|---|---|
| P0 · 01 | 统一 BSDF · [Bevy PBR](https://github.com/bevyengine/bevy/blob/v0.16.1/crates/bevy_pbr/src/render/pbr_lighting.wgsl) | 先统一太阳与灯具的 GGX、Smith 遮蔽和 Fresnel。用相同入射方向与辐照度比较高光，覆盖粗糙度阶梯、掠射和白炉能量。 |
| P0 · 02 | HDRI 重要性采样 · [Yocto/Trace](https://github.com/xelatihy/yocto-gl/blob/7e35c631b5ee29f1a7ee1010c5dcf0879aa3dcf3/libs/yocto/yocto_trace.cpp) | 按亮度和立体角建立采样分布。验证概率归一、极区、全黑贴图与小亮窗，比较固定采样数的噪声。 |
| P0 · 03 | 多重重要性采样（MIS）与间接光 · Yocto/Trace | 合并 BSDF 和光源采样。以多种子、高采样参考检查均值与方差，防止重复计光和零概率除法。 |
| P0 · 04 | 摄影曝光与色彩 · [Godot](https://github.com/godotengine/godot) / [Tony McMapface](https://github.com/h3r2tic/tony-mc-mapface) | 先统一 ISO、光圈、快门与 EV100，再对照显示变换。固定灰卡、暗部和窗外高光，保留线性 HDR，检查重复编码。 |
| P0 · 05 | 多层幕墙 · Bevy / [Yocto/Scene](https://github.com/xelatihy/yocto-gl/blob/7e35c631b5ee29f1a7ee1010c5dcf0879aa3dcf3/libs/yocto/yocto_scene.cpp) | 复用 #26、#28。先验证相机复用与介质参数保持，再测双层空气间隙、全反射及米与毫米等价。 |
| P1 · 06 | 实时反射与降噪 · [FidelityFX SSSR](https://github.com/GPUOpen-Effects/FidelityFX-SSSR) / [Denoiser](https://github.com/GPUOpen-Effects/FidelityFX-Denoiser) | 对照静止、移动、遮挡解除与离屏反射，记录残影、回退和 GPU 帧时。 |
| P1 · 07 | 大场景 · [NanoRT](https://github.com/lighttransport/nanort) / [meshoptimizer](https://github.com/zeux/meshoptimizer) | 沿用 #29 双路径基准，分开记录建树、遍历、显存和输出差异。只优化展示副本，保留对象与面身份。 |
| P2 · 08 | 烘焙与轻量发布 · [xatlas](https://github.com/jpcy/xatlas) | 在派生网格验证光照 UV、接缝、重叠与增量失效，核对首屏字节和原模型不变。 |

每个实现 PR 聚焦一个可验证行为。固定输入、机位、分辨率和采样预算，报告原版、候选、失败与退化。区分算法参考、依赖调用、代码或资产移植，按具体版本和文件核实许可，保留适用的版权与许可文本。跨语言移植同样核查。未获确认的外部代码和资产不得入仓。
