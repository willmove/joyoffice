# JoyDeck 自研栅格输出和依赖来源复核

替换渲染回读、预乘 Alpha 还原与 PNG／JPEG 打包。无效的横坐标返回透明像素。Windows 桌面及 CLI 生产构建仍有 110 个带 DeckCraft 映射的 Rust 文件，无映射到旧构建脚本的输入。

三个 PPTX 共 13 页的 PNG 与替换前逐字节一致。编码单测覆盖透明和半透明像素、坐标边界及 PNG／JPEG 分辨率。Windows 在约 90 MB 项目上验证编辑、撤销重做、原生及 PPTX 另存、独立重开，并核对恢复模型、源包及图表关系。

PowerPoint 16 生成的七页渐变、三页地图另存输出均回存成功。冻结 14cbb296 阅读器可重开两个 PPTX。地图的编辑状态与现版存在既有差异，严格结构对照使用紧邻产品基线。

重新下载三份锁定依赖的原始 crate 并核对 Cargo.lock。mac 0.1.1 和 seahash 4.1.0 的归档没有独立许可文件。Pathfinder 0.5.1 的源文件内含双许可声明，与已保存的上游 Apache 和 MIT 原文相符，发行记录中的精确提交仍待定位。

[冻结、Windows 和生产路径记录](regression.json)
