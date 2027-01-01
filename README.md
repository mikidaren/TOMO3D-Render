# TOMO Render

**建筑摄影优先的独立渲染系统。** 建筑师在 TOMO3D 设定镜头与材质，在桌面预览，在发布阶段预计算高成本光照，由 Showcase 交付只读画面。TOMOAI 可建议参数，最终选择权留给建筑师。

当前优先执行 [原版迁入与替换](MIGRATION.md)。[源文件](upstream/tomo3d) 按 TOMO3D 的 d3e05ed 原路径冻结。宿主未切换。

[产品需求](docs/REQUIREMENTS.md) · [架构](ARCHITECTURE.md) · [路线图](ROADMAP.md) · [验收](docs/ACCEPTANCE.md) · [当前状态](docs/STATUS.md) · [GitHub 里程碑](https://github.com/mikidaren/TOMO3D-Render/milestones)

## 接手

先读 [AGENTS.md](AGENTS.md) 和 [DOT 手册](docs/DOT-PLAYBOOK.md)。从[主线 #1](https://github.com/mikidaren/TOMO3D-Render/issues/1) 找任务。Node.js 22+ 在仓库根目录运行以下命令，无需安装依赖。

```sh
node tools/check-handoff.mjs
node --test tools/check-handoff.test.mjs
```

两条命令仅核对治理文件与任务关系。渲染效果由独立审片和实测判定。
