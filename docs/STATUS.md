# 当前状态

## 当前任务重点

以 [#30](https://github.com/mikidaren/TOMO3D-Render/pull/30) 为学习索引，按[路线图](../ROADMAP.md#当前重点)推进。下一项从太阳光与灯具的 BSDF 一致性开始，再做 HDRI 重要性采样与 MIS。#28 的玻璃透射率标定和 #29 的可选分桶 BVH 已合并至 7c6ca57，复用已有工作。所有后续学习类 PR 正文单列 `Refs #30` 并关联具体任务。

## 基线与验收记录

主线按 [#15](https://github.com/mikidaren/TOMO3D-Render/issues/15) 和 [迁入说明](../MIGRATION.md) 执行。锁定 TOMO3D d3e05ed，851 个原始文件只读。#14 已合入，仅作实验对照。开工前复核 [Agent 规则](../AGENTS.md)、[手册](DOT-PLAYBOOK.md)、main 和全部开放 PR。

2027-01-02 实测基线 0e2dc9b。候选 Still 已支持 [物理玻璃](https://github.com/mikidaren/TOMO3D-Render/blob/main/docs/closed-glass.md)、平行光线边界、薄玻璃偏移和末次逃逸。TR01 校验数值数组，原生彩色路径可在像素内响应取消。旧项目保留原有玻璃模式。未改原仓或发布。

- Windows 独立构建，原版完整 Release 49 项，该基线候选含 TR01 队列 61 项，均通过。普通调试套件默认忽略 2 个重测试。WASM 保留 31 个旧声明。默认六帧与 #25 相同。早期共享构建目录误用旧程序的结果已作废，见 [回归说明](https://github.com/mikidaren/TOMO3D-Render/blob/main/docs/STILL-REGRESSION.md)。
- 真实 Chrome 模块 Worker 使用候选 WASM，六组默认输入逐字节匹配原生。测试分两带读取完整帧、空天空复用、移位相机复用与全新上传对照、提交后立即终止、重建后读取跨分带区域。负例把 museum 参考副本的字节 37 翻转一位，页面报 Failed 且定位到 37。
- 复现时按回归说明生成 16 spp 的候选原生帧和同版本 web 绑定。用 Node 24 执行 `node tools/stage-worker-check.mjs WEB FRAMES NEW_DIRECTORY`，依次传入绑定目录、含 frames.csv 的目录和新目录。仅在本机回环地址提供该新目录，使用 Chrome 打开其 index.html。完成条件为标题 Complete 和六行 OK。不得直接从 file URL 运行模块 Worker。
- Worker 测试不证明执行中抢占、宿主 UI 调度、真实 GPU、Tauri 窗口、CLI 全链或生产热切换。浏览器校验为本地实测。玻璃专项仍需对照真实宿主的渲染请求，验证物理玻璃配置在重新取景与快照复用时保持一致。未经授权不改宿主原仓。
