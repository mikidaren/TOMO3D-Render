# TOMO3D 渲染迁入与替换

[任务 #15](https://github.com/mikidaren/TOMO3D-Render/issues/15) 是当前首要依赖。先冻结原版，再在相同输入和接口上重写。#14 保留为独立实验，不作为宿主基线。模型、案例只读。禁止在原仓直接试换、覆盖原工程或重新发布。

## 基线与归属

源 [mikidaren/TOMO3D @ d3e05ed](https://github.com/mikidaren/TOMO3D/tree/d3e05ed3216004794af47b2a43d04596b2a7e210)。本仓采用按路径提取的源码快照，完整提交历史在源仓。保留原始路径、文件内容、Git 对象 ID 和许可。索引见 [render.lock.json](upstream/render.lock.json)。分类规则和直接导入扫描见 [提取器](tools/render-baseline.mjs)。未声明整个编辑器可在本仓独立运行。

| 路径位于 upstream/tomo3d | 迁入内容 |
|---|---|
| crates/tomo-render-gpu | 原生与 WASM 配置、CPU 追踪、并行分带、科学计算、GPU、WGSL、实例、玻璃、灯光及测试 |
| crates/tomo-cli/src/render.rs 与 render/ | CLI 软件渲染、精确投影、材质、相机、天空、环境与阴影 |
| apps/desktop/src-tauri | 原生渲染任务、IPC、取消及释放、命令注册 |
| apps/desktop/src/render | RenderPane、相机与灯光控制、天气、动画、批量与输出、Worker、测试 |
| apps/desktop/src 下的 viewport、materials、scenes、tomoAsset | 视口、材质、场景、资产、编辑和宿主直接依赖 |
| apps/desktop/public | finishes、hdri、tomo-assets 及原许可 |
| 脚本、工作流、宿主及参考文件 | 用于恢复构建环境和核对边界。归档内工作流不在本仓执行 |

保留 [AGPL 原文](upstream/tomo3d/LICENSE)、[商业条款](upstream/tomo3d/LICENSE-COMMERCIAL.md)、[第三方声明](upstream/tomo3d/THIRD_PARTY_NOTICES.md) 与逐项资产声明。不得默认新授权。运行时生成物不进快照。编辑历史、精确几何、文档所有权和其余传递依赖均由固定版本宿主提供。按路径和静态引用识别，动态资源和外部插件须在集成时另测。

## 隔离装配与回退

在本仓根目录运行。SOURCE 指含锁定提交的 TOMO3D Git 仓，输出必须为不存在的同级目录。需要 Git、Node 22 和 tar。装配只读 Git 对象，不使用宿主工作区的未提交改动。失败目录不用于构建。

```sh
node tools/render-baseline.mjs verify ../TOMO3D
node tools/stage-render.mjs ../TOMO3D ../host-original
node tools/stage-render.mjs ../TOMO3D ../host-next ../candidate
```

候选目录按原相对路径放置修改文件。工具只允许已有渲染核心、面板、材质场景、CLI 渲染和原生 trace 通道的源码，拒绝越界文件和符号链接。候选构建失败时继续用 host-original。当前实现的是构建前一条命令装配，未提供生产热切换。新增文件、拆包、宿主入口和资源变更需独立评审。

## 验证

```sh
node tools/render-baseline.mjs verify
node tools/check-tr01.mjs
cargo test --locked --manifest-path upstream/tomo3d/crates/tomo-render-gpu/Cargo.toml --target-dir target/original
cargo build --locked --release --target wasm32-unknown-unknown --manifest-path upstream/tomo3d/crates/tomo-render-gpu/Cargo.toml --target-dir target/original
wasm-bindgen --target web --out-dir target/web --out-name tomo_render target/original/wasm32-unknown-unknown/release/tomo_render_gpu.wasm
node tools/check-render-api.mjs target/web/tomo_render.d.ts
```

候选覆盖范围由 tools/render-overlay.mjs 约束。除原始清单允许的替换，只有 crates/tomo-render-gpu/src/trace 下的 direct.rs、sky.rs、exposure.rs 可新增。新增文件采用独占复制，遇到宿主同名路径即失败。失败后不使用未完成的输出目录。回滚使用独立的 host-original 目录，永不在原仓上装配。运行 node --test tools/check-handoff.test.mjs 可校验实际候选、错误路径与冲突拒绝，完整验证仍需上方固定源仓。

使用 wasm-bindgen 0.2.130。把 target/web 放入隔离宿主 apps/desktop/public/tomo-render 后，在 apps/desktop 执行 npm ci --ignore-scripts 和 node node_modules/typescript/bin/tsc --noEmit。声明检查覆盖 Renderer、Still、open 的原始签名，不保证行为相同。重建快照仅在新工作区且 upstream 不存在时执行 node tools/render-baseline.mjs import ../TOMO3D。

## 重写顺序

1. **内核**。以原版 trace、精确投影和 WGSL 为对照。固定米制、坐标、线性色彩与相机参数，验证光照组合、间接光、玻璃界面反射、透射、吸收、能量及多层误差。原生几何和绑定不降级。
2. **引擎**。保持 Renderer、Still、open、Worker 消息和 TR01 二进制协议。核对 render_trace_start、next、close 和 render_science，测取消、迟到、资源释放、预览与高质量烘焙。TOMO3D 渲染运行不引入 Three.js。迁入的历史依赖仅保留兼容信息。
3. **界面**。以 RenderPane 操作链为准，建筑摄影机、移轴曝光、灯光、玻璃、材质与环境资产库、天气氛围、黑玻璃城市代理、预览和批量输出逐项替换。重开旧项目核对用户覆盖。
4. **切换**。新旧构建双测，核对包体、内存、画面与回退。非作者复核及用户授权后再通过单独宿主 PR 接线。不得直接删除旧路径。
