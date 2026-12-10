# JoyDeck 原生地图图表和色标档位

冻结基线为 14cbb296，产品对照为 6782379a。用微软的原生 Excel 工作簿，在本机 Excel 16 把两个地图复制进 PowerPoint 16。真实样本指向 Office 2016 的 ChartEx 地图兼容分支。JoyDeck 验证该分支对应的图表部件与关系后读为可编辑地图，其他分支仍可显示原图像回退。新增字段保留原生样本的三档色标设置，重建时按原有档位绘制。[微软地图示例](https://support.microsoft.com/en-us/excel/create-a-map-chart-in-excel)

原生文件保留另存，解包部件逐字节一致。单独复制小样本，移出地理缓存以测通原生编辑入口，再修改数据和标题，显式重建图表。两份输出均通过 PowerPoint 16.0.20625.20142 回存重开，冻结阅读器也可重开。完整样本在 Windows 桌面通过增页、撤销重做、另存、新进程重开和原图表包关系读回。17 份冻结对照文稿完成 234 次读回和 100 次写出，50 对解包输出一致。

完整样本的原始图表 XML 使 JoyDeck 原生保存的模型清单超过 8 MiB，继续用原 PPTX 保留测试缓存。显式数字和百分比子节点仍被本机 Excel／PowerPoint 拒绝。Markup Compatibility 可让 Office 打开带回退的文件，回存时会去掉非原生分支中的断点。两项限制纳入后续验证。

[模型、PowerPoint 与 Windows 回归](regression.json)
