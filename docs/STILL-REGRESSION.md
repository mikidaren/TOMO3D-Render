# Rust Still 原生与 Chrome 对照

2027-01-02，候选 b9f3f7c162e2c9c6c12628e80ac0263d660da185，原版 TOMO3D d3e05ed。仅用于回归，未改动建筑样板或宿主。Windows，Rust 1.100.1，wasm-bindgen 0.2.130，Chrome 无头模式。沿用原仓 tests/architecture 下的六组固定输入、192×128、16 spp、降噪、默认材质模式。物理吸收另由 closed_glass 测试覆盖。

| 输入 | 原版原生与候选 Chrome 差异像素 | 最大通道差 | 候选原生与候选 Chrome 差异像素 |
|---|---:|---:|---:|
| museum | 22 | 4 | 0 |
| living | 377 | 14 | 0 |
| curtain | 9523 | 15 | 0 |
| night | 5896 | 18 | 0 |
| garden | 0 | 0 | 0 |
| district | 0 | 0 | 0 |

每行 24576 像素，比较 RGBA8 四通道。跨版本差异包含末次交互后重新可见的环境光，尚未逐像素归因。相同版本一致只证明这组输入输出一致，不代表视觉验收或 GPU 实测。

## 复现

1. 按 [装配说明](../MIGRATION.md) 分别生成原版与候选目录。使用不同的 CARGO_TARGET_DIR 和 TOMO_FRAMES，均为绝对路径。两份同名同版本 crate 共用 target 时曾误跑原版程序，该轮候选结果已作废。
2. 在各自装配目录设置 TOMO_FRAMES 指向该目录的 crates/tomo-render-gpu/target/frames，TOMO_SPP 为 16。执行下方命令。原版 49 项，候选 55 项，均无忽略。候选日志应出现 thin_glass_survives_distant_geometry、parallel_boundary_keeps_exact_edges_and_rejects_exterior 和 last_glass_interface_still_sees_sky_and_finite_lights。
3. 从候选构建 WASM，按装配说明生成 web 绑定，放在隔离宿主 apps/desktop/public/tomo-render。仅在本机回环地址提供静态文件，用 Chrome 打开 crates/tomo-render-gpu/tests/architecture/compare.html，等标题变为 Complete，读取所有六行。保持 WASM 不变，分别映射原版与候选的 frames 输入，勿复用浏览器缓存。
4. 在隔离的 apps/desktop 下执行 npm ci --ignore-scripts 和 node node_modules/typescript/bin/tsc --noEmit。本次通过。CI 自动跑原生测试与帧尺寸检查，浏览器对照和宿主类型检查为本地实测。

```sh
cargo test --release --locked --manifest-path crates/tomo-render-gpu/Cargo.toml -- --include-ignored --test-threads=1 --nocapture
```
