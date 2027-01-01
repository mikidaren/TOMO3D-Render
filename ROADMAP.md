# TOMO Render 路线图

[R0 主线 #1](https://github.com/mikidaren/TOMO3D-Render/issues/1) 负责立项与接力。R1 起按前置任务的实际合入和独立验收推进。职责为路径所有权，不代表已经派工。阶段编号表示交付次序，#8 可在 #5 后与 #6 并行。

| 任务 | 阶段 | 负责人 | 前置 | 主路径 | 成果 |
|---|---|---|---|---|---|
| [#13](https://github.com/mikidaren/TOMO3D-Render/issues/13) 独立 Rust 光线传输核心 | [R1](https://github.com/mikidaren/TOMO3D-Render/milestone/1) | A1 | 无 | `crates/core/` | 线性帧、反射、折射、吸收和数值正反例。 |
| [#2](https://github.com/mikidaren/TOMO3D-Render/issues/2) 冻结宿主边界与渲染快照 | [R1](https://github.com/mikidaren/TOMO3D-Render/milestone/1) | A1 | 无 | `contracts/` | 只在本仓对合成数据编码两次，稳定关联对象、面、材质与相机。验证 Z-up → Y-up 仅一次，读回包围盒误差 ≤1 mm。 |
| [#3](https://github.com/mikidaren/TOMO3D-Render/issues/3) 独立数值和性能基线 | [R1](https://github.com/mikidaren/TOMO3D-Render/milestone/1) | A6 | #13 | `benchmarks/` | 独立求交参考、光学误差分布、收敛与吞吐。 |
| [#4](https://github.com/mikidaren/TOMO3D-Render/issues/4) 摄影机、曝光与色彩管理 | [R2](https://github.com/mikidaren/TOMO3D-Render/milestone/2) | A2 | #3 | `crates/camera/` | 同一构图保存重开，移轴校正垂线，输出灰卡、亮部、暗部和线性 HDR。 |
| [#5](https://github.com/mikidaren/TOMO3D-Render/issues/5) 太阳、天空、人工灯与间接光 | [R2](https://github.com/mikidaren/TOMO3D-Render/milestone/2) | A2 | #4 | `crates/lighting/` | 正午、阴天、蓝调时刻输出直射、间接、阴影和合成通道。檐下、柱脚、室内外都能独立检查。 |
| [#6](https://github.com/mikidaren/TOMO3D-Render/issues/6) 分层幕墙玻璃与透射验证 | [R3](https://github.com/mikidaren/TOMO3D-Render/milestone/3) | A3 | #5 | `crates/materials/` | 验证法向、斜视、掠射和双层幕墙。独立输出环境反射、玻璃本体参数、透射、吸收及合成。 |
| [#7](https://github.com/mikidaren/TOMO3D-Render/issues/7) TOMO 建筑材质库与宿主映射 | [R3](https://github.com/mikidaren/TOMO3D-Render/milestone/3) | A3 | #6 | `catalog/materials/` | 交付玻璃、铝、混凝土、石材、木、陶板、沥青、水各一项授权样本，提供真实尺度与昼夜球样和墙样。 |
| [#8](https://github.com/mikidaren/TOMO3D-Render/issues/8) 黑色半透明城市与近景资产 | [R4](https://github.com/mikidaren/TOMO3D-Render/milestone/4) | A4 | #5 | `catalog/environment/` | 仅以半透明黑玻璃体块表达城市。近景树木、行人和家具提供尺度与 LOD，记录来源、预算和再分发范围。 |
| [#9](https://github.com/mikidaren/TOMO3D-Render/issues/9) 天气、时段与环境联动 | [R4](https://github.com/mikidaren/TOMO3D-Render/milestone/4) | A4 | #7、#8 | `crates/environment/` | 在同一街景切换晴、阴、金色、蓝调、雨后、雪和夜景。至少联动天空、灯光、地表与反射。 |
| [#10](https://github.com/mikidaren/TOMO3D-Render/issues/10) 分级烘焙与增量发布 | [R5](https://github.com/mikidaren/TOMO3D-Render/milestone/5) | A5 | #9 | `crates/bake/` | 提供快速预览和高质量离线预计算。修改材质与日照后按依赖重建，记录首屏和后续字节。 |
| [#11](https://github.com/mikidaren/TOMO3D-Render/issues/11) 仓内适配接口与回滚模拟 | [R5](https://github.com/mikidaren/TOMO3D-Render/milestone/5) | A5 | #2、#10 | `adapters/` | 只用本仓测试替身检查适配契约，TOMOAI 只经宿主提交参数建议。离线子路径可运行，锁 B 的设备仅支持 A 时不加载大场景。 |
| [#12](https://github.com/mikidaren/TOMO3D-Render/issues/12) 独立套件验收 | [R6](https://github.com/mikidaren/TOMO3D-Render/milestone/6) | A6 | #11 | `benchmarks/` | 测量精度、稳定性、性能与资源释放。独立复核后另行启动宿主接入。 |

每项反例见对应 Issue。主 DOT 以 [验收协议](docs/ACCEPTANCE.md) 与独立证据更新[状态](docs/STATUS.md)。所有阶段只改本仓。原仓接入在整套验收后另行安排。
