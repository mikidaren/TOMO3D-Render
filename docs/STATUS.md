# 当前状态

当前主线为 [#15](https://github.com/mikidaren/TOMO3D-Render/issues/15) 和 [迁入说明](../MIGRATION.md)。锁定 TOMO3D d3e05ed，共 851 个原始文件。保留来源许可和独立宿主依赖。#14 仅作实验对照，合并前须协调路线与文档，不得覆盖迁入状态。

已核验原版 Rust 测试 47 项通过、2 项上游默认忽略，WASM release 构建和 31 项声明核对通过，隔离宿主 TypeScript 检查通过。替换探针仅验证文件选择，两份宿主隔离。未验证真实 GPU、桌面 Tauri 交互、CLI 全链、生产切换和重写后的画质。未修改原仓，未部署。

下一步在原版上锁定 TR01 数据包和 Worker 的请求、取消与回收行为，再动光学内核。工作前先核对 [Agent 规则](../AGENTS.md)、[手册](DOT-PLAYBOOK.md) 和全部开放 PR。
