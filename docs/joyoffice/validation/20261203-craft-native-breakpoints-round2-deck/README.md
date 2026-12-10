# JoyDeck 地图色标断点和大型原生图表回归

冻结基线为 14cbb296，产品对照为 ac28ad43。样本来自微软发布的原生 Excel 地图工作簿，在本机 Excel 16 复制为 PowerPoint 的地图图表。显式断点覆盖负数、小数和百分比。JoyDeck 读入 ChartEx 或由 PowerPoint 创建的标准形状标签，按断点生成预览。重建 PPTX 时，标准标签保留断点，PowerPoint 16.0.20625.20142 使用自己的自动色标。[微软原生地图样本](https://support.microsoft.com/en-us/excel/create-a-map-chart-in-excel) · [PowerPoint 形状标签](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.shape.tags)

| 验收 | 结果 |
| --- | --- |
| 原 PPTX 保留另存 | 含显式断点的原始包解包部件一致。Windows 编辑后另存重开，图表包部件和关系一致。 |
| 显式断点重建和 PowerPoint 回存 | 两份断点样本以可编辑地图打开并回存，断点准确读回。预览分别命中三档设定颜色。冻结阅读器可打开回存输出。 |
| 完整地图重建和 PowerPoint 回存 | 两张地图的可见系列缓存从源到重建输出字节一致。PowerPoint 回存后两份缓存仍在，Office 重编码了缓存。冻结和候选阅读器均可重开。 |
| 大型原生项目 | 完整样本首次保存后重开。模型清单从 40,782,748 字节降到 201,541 字节，两个原图表 XML 的六个分段逐字节读回。冻结阅读器可打开精简模型。 |
| Windows 桌面编辑 | 大型项目增页、撤销重做、另存为 PPTX 并重开，图表包部件和关系一致。较小的原生断点项目另存重开，断点数值一致。 |
| 冻结样本对照 | 17 份样本共 234 次读回、100 次写出，50 对解包写出结果一致。 |

完整地图项目首次保存约 60 MB。保留原模型恢复副本后再次另存为 JoyDeck 原生文件达到了现有 64 MiB 输出限制。

[模型、PowerPoint 和 Windows 回归记录](regression.json)
