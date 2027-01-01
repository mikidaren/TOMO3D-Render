# CPU 光学实验

仅用于独立数值对照。宿主替换以 [迁入基线](../../MIGRATION.md) 为准。原版 Still、TR01、材质和视口接口保持不变。此 crate 不接入生产。

仓库根目录执行 cargo test --workspace --offline --locked。单线程与并行使用固定像素种子，取消不返回半帧。玻璃直射限独立平行板，未支持嵌套介质、焦散及非平行出口透光。
