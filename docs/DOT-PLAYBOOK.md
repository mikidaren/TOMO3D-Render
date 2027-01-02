# DOT 持续开发手册

## 认仓与恢复

仅在用户授权实施后启动。以下命令均在任务仓执行。无可用 CLI 时用已授权的 GitHub 连接执行等价查询。不得把凭据写进日志。

```sh
git remote -v
git fetch origin main
git rev-parse origin/main HEAD
git status -sb
git worktree list
gh api --paginate "repos/mikidaren/TOMO3D-Render/pulls?state=open&per_page=100" --jq '.[] | [.number,.draft,.head.ref,.base.ref]'
```

核对 [状态页](STATUS.md)、[分工表](../ROADMAP.md)、主线与目标 Issue 评论。远端占用和已合入提交优先。任务失联时先复跑末次命令，联系原负责人，不凭超时接管。工作区有改动时从已确认基线建立独立 worktree。

## 六个职责

| 角色 | 独占写入范围 | 负责结果 |
|---|---|---|
| 主 DOT | 根文件、docs、tools、.github | 发布任务卡、冻结接口和验收、串行分配 PR 名额、跨仓协调 |
| A1 | contracts、crates/core | 只读快照、稳定身份、单位、能力和修订 |
| A2 | crates/camera、crates/lighting、crates/gpu | 摄影机、光照、渲染通道和后端 |
| A3 | crates/materials、catalog/materials | 材质、玻璃、物理标定和库 |
| A4 | crates/environment、catalog/environment | 天空天气、近景资产、抽象城市 |
| A5 | crates/bake、adapters | 预计算、缓存、桌面及 Web 适配 |
| A6 | benchmarks | 非作者视觉监督、独立读回、性能和回归。禁止修改被测实现 |

目录为规划。按实际可用人员分配，不要求凑满六路。A6 在实现前锁定镜头、参考、测量和反例，交付后独立复核。若 A6 是该项作者，主 DOT 指派其他非作者。单人无复核者时保留待审。多任务共用一个接口时由 A1 提案、主 DOT 冻结一对正反例，消费者验证后才分派。

## 可复制任务卡

```text
仓库 / Issue / 负责人及实际模型（不明写未知） / 基线 SHA / 分支
前置任务和版本 / 可写路径 / 禁改路径 / 并行冲突
用户动作 → 可观察结果 / 必须保留的行为
输入许可和摘要 / 固定镜头与参数 / 预算 / 正例及反例
复现命令 / 证据路径 / 已过、失败、缺测 / 独立复核人
当前提交 / 回滚点 / 阻塞解除条件 / 下一条操作
```

涉及外部渲染方法时，在任务卡记录 [#30](https://github.com/mikidaren/TOMO3D-Render/pull/30) 和[当前重点](../ROADMAP.md#当前重点)中的对应项。创建或更新 PR 后读取正文，确认已单列 `Refs #30`，同时保留本仓任务引用。跨仓引用写 `Refs mikidaren/TOMO3D-Render#30`。

## 交付与节奏

- 主 DOT 每次先查全仓再分配名额。最多 5 个开放 PR，包含草稿。相同任务复用 PR，禁止无关拼单。PR 写 Refs #1 和本仓任务号，不关闭主线。开后复查，竞态超额时保留提交并撤回本人多开项。
- 前置未合入只做允许的本地准备。首次失败保留原始记录，区分代码、数据、设备、CI 和许可问题。两次相同失败且没有新证据就改用对照实验。CI 受限时推进独立检查，不伪造通过。
- 持续任务约每 30 分钟汇报新证据、约两小时复核合并机会，关键阻塞即时记录。无变化不重复空报。每五小时或会话结束前更新任务评论，主 DOT 汇总状态。文档不自动启动调度。
- 交接核对 main、PR、资产授权与回滚点。仅清理本人已不需要的分支。重复或停止任务记录原因。外部发布、宿主迁移和可见性变更另行授权。
