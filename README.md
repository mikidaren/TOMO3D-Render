# TOMO Render

**建筑摄影优先的独立渲染系统。** 建筑师在 TOMO3D 设定镜头与材质，在桌面预览，在发布阶段预计算高成本光照，由 Showcase 交付只读画面。TOMOAI 可建议参数，最终选择权留给建筑师。

当前为 **R0 设计基线**。本仓提供规范、任务、反例与自动检查。尚未移入引擎代码，未替换任何宿主后端。

[产品需求](docs/REQUIREMENTS.md) · [架构](ARCHITECTURE.md) · [路线图](ROADMAP.md) · [验收](docs/ACCEPTANCE.md) · [当前状态](docs/STATUS.md) · [GitHub 里程碑](https://github.com/mikidaren/TOMO3D-Render/milestones)

## 第一项实验

固定威利斯塔的天际线、街道仰视和入口三镜。先只换光照，再只换玻璃，最后比较后端。用同一组原始帧、运动轨迹和性能数据判断差异。现有入口是外观研究，不能代表已完成的大堂。

城市只用半透明黑玻璃体块交代体量和远近。把画质预算留给主楼、玻璃后的空间、人与建筑接触的近景。

## 接手

先读 [AGENTS.md](AGENTS.md) 和 [DOT 手册](docs/DOT-PLAYBOOK.md)。从[主线 #1](https://github.com/mikidaren/TOMO3D-Render/issues/1) 找任务。Node.js 22+ 在仓库根目录运行以下命令，无需安装依赖。

```sh
node tools/check-handoff.mjs
node --test tools/check-handoff.test.mjs
```

两条命令仅核对治理文件与任务关系。渲染效果由独立审片和实测判定。
