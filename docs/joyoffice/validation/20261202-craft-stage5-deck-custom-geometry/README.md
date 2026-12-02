# JoyDeck 阶段 5 自定义几何替换

2026-12-02 在 Windows x64 从远程主线 `76192687` 开始验证。阶段 0 冻结参考为 `14cbb296`。

## 生产切换

PPTX 的 `a:custGeom` 通过新的 DrawingML 路径编解码器读写。它按路径坐标空间依次求值调整量和指南，使用共用椭圆弧计算，保留路径顺序及填充和描边标志。重新生成时，将求值后的轮廓转换为 DrawingML 整数坐标。保留另存继续按 OPC 部件核对。[ECMA-376](https://ecma-international.org/publications-and-standards/standards/ecma-376/) · [DrawingML CustomGeometry](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.drawing.customgeometry)

PPTX 输出与渲染共用一个流式路径解析器，统一识别旧文稿中的紧凑数字、重复坐标、指数和绝对坐标小写指令。原 DeckCraft 自定义几何模块已移除生产调用并登记退役，历史指纹保留在来源账本。来源门禁通过 272 个活跃文件和 21 个退役记录的校验。[路径读写](../../../../crates/joydeck-pptx/src/custom_geometry.rs) · [原生路径解析](../../../../crates/joydeck-geom/src/custom_path.rs) · [来源账本](../../../../licenses/deckcraft/file-map.json)

## 兼容性验证

| 范围 | 结果 |
| --- | --- |
| 自由形状 | PowerPoint 16 原生样本的自定义几何模型与最新主线和冻结版一致，候选与冻结版的页面像素逐字节相同。保留另存的 37 个解压部件与原件逐字节一致。 |
| 紧凑路径 | 将同一原生文稿改写为紧凑小写路径。主线版本对两种路径的画面有差异，候选版的两份画面逐像素一致，重新生成的 PPTX 由候选读回后模型一致。 |
| PowerPoint `16.0.20625.20142` | 原件、保留另存、重新生成、紧凑路径导出的 4 份文件均完成保存副本、重开以及冻结版和候选版读回。 |
| 当前主线全量差分 | 以 `76192687` 的未改动构建为比较端，17 份文稿完成 100 份写出和 234 次读回，50 对输出的全部解压部件逐字节一致。 |
| 历史全量对照 | 原有冻结交换脚本遇到主线已存在的母版名称变化。样本 `public-format-20.pptx` 的冻结名称为 DeckCraft，最新主线与候选均为「现代商务」，该样本的两份当前模型完全相同。 |
| 工程与 CLI 回归 | Windows 通过 1,096 项 Rust 测试及 fmt、严格 Clippy、文档和工程门禁。R1–R7 通过 126 项 CLI 检查。 |

Windows 的定向测试与回存文件保留在工作区的 `target/craft-stage5-custom-path` 中。工程测试入口为 `cargo xtask check joydeck`，交换基线使用 `scripts/joydeck/check-stage3-package-exchange.py` 的语料。
