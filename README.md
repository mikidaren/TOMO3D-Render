# TOMO Render

独立 Rust 建筑渲染内核。无第三方依赖。当前只在本仓开发，不加载其他渲染引擎，不制作案例，不改宿主。套件独立验收后再讨论接入。

## 使用

Rust 2024。调用 tomo_render_core 的 Scene::new 构建只读 BVH，Scene::intersect 查询最近表面，Scene::render 接收 Camera、Light、Settings，返回从左上逐行排列的线性 RGB 浮点帧。Frame::ppm(ev) 输出 sRGB 预览。接口调用和数值断言见 [集成测试](crates/core/tests/transport.rs)。

```sh
cargo test --workspace --locked --offline -- --nocapture
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo fmt --all --check
node tools/check-handoff.mjs
node --test tools/check-handoff.test.mjs
```

[状态与限制](docs/STATUS.md) · [架构](ARCHITECTURE.md) · [需求](docs/REQUIREMENTS.md) · [路线](ROADMAP.md) · [验收](docs/ACCEPTANCE.md) · [Agent](AGENTS.md) · [接力](docs/DOT-PLAYBOOK.md) · [主线](https://github.com/mikidaren/TOMO3D-Render/issues/1)
