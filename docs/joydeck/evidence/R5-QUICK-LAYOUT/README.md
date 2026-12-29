# JoyDeck 图表快速布局实测（JD-503、JD-508）

2026-12-29 在 Windows 上对照 Microsoft PowerPoint 16.0 Build 20625 与 WPS 演示 12.1.0.30323。用两个应用各自的 Chart.ApplyLayout 生成原生样本，核对图表元素后再检查由 JoyDeck 导出、两个应用分别打开并另存的 PPTX。

## 可用范围

选中一个未锁定的普通二维图表，进入「图表设计 → 快速布局」。菜单提供图示、可朗读的中文或英文元素说明，以及当前匹配项。布局编号沿用 PowerPoint 同族图表的编号。下表 WPS 编号只表示本机该版本 COM 调用的实测结果，不能据此推断菜单顺序或其他版本。

| 图表 | JoyDeck / PowerPoint | 本机 WPS 对应参数 |
| --- | --- | --- |
| 簇状柱形图 | 1、2、3、4、5、7、8、9 | 0、1、2、3、4、6、7、8 |
| 普通折线图 | 1、2、3、4、5、7、9、10 | 0、1、2、3、4、6、8、9 |
| 饼图 | 1、2、3、4、5、6、7 | 0、1、2、3、4、5、6 |

- 例如柱形布局 2 在顶部放图例，显示数值，隐藏纵轴。柱形和折线布局 5 显示带图例项的图表数据表。饼图布局 1 同时显示类别和百分比，布局 4 显示类别和值。
- 已存在且布局保留的标题沿用原文。关闭标题会移除其文本，重新添加会使用默认文本，撤销可恢复原状。切换布局是一个可以撤销和重做的编辑步骤。当前项依据图表元素识别，在 PPTX 中不保存私有布局编号。
- 仅支持有数据的单组分类图。普通折线的带标记变体共用菜单，原生样本以无标记折线为准。最多 64 个系列、4096 个类别、65536 个单元格。数据表布局最多 8 个系列和 16 个类别。日期轴、多级类别、组合或次轴、三维图、含逐点标签的导入图不开放这组预设。
- 布局写回保留原有工作簿、缓存、样式和未修改的图表内容。遇到需要删除且带扩展的标题或图例等歧义结构会拒绝写回。未涵盖仅末点标注、特定系列标注、特殊位置和标签避让的完整算法。不同程序的字体、标签间距、数据表留白和折线图例样式存在差异。未验证像素一致性或其他平台原生版本。

## 证据和复验

[元素矩阵](elements.csv) 记录 23 个原生布局的对照结果。每个文件的元素来自幻灯片实际引用的图表关系。按系列覆盖优先于分组的顺序检查数值、百分比和类别标签，包括系列显式删除标签的情况。另核对标题、图例位置、两个轴的标题、纵轴可见性、主次网格线、数据表和图例键。PowerPoint 把多系列柱形图改为饼图时可能保留其他系列，核验要求全部系列的标签开关相同。

在仓库根目录运行以下命令。离线检查使用仓库自带的 `independent.pptx` 和 Python 标准库，逐个创建图表、应用布局、撤销和重做后检查实际输出的 PPTX。

```powershell
cargo xtask check joydeck --validation
cargo xtask build joydeck
python docs/joydeck/evidence/R5-QUICK-LAYOUT/verify.py --cli target/debug/joydeck-cli.exe
```

[核验脚本](verify.py) 也可读取外部样本。将 PowerPoint 与 WPS 生成的单页单图表文件放入 `refs`，文件名使用 `MS-51-default.pptx`、`WPS-51-default.pptx`、`MS-51-l1.pptx`、`WPS-51-l0.pptx` 的形式。图表类型 51、4、5 分别表示柱、线、饼。`saved` 存放 JoyDeck 导出的 `51-l1.pptx` 等，`saved/MS` 与 `saved/WPS` 存放原生软件打开并另存后的同名文件。每个文件中仅第一张幻灯片包含一个待测图表。

```powershell
python docs/joydeck/evidence/R5-QUICK-LAYOUT/verify.py refs --saved saved --cli target/debug/joydeck-cli.exe
```

本次实测共核对 230 份结果，包含 46 个原生基准、23 个 JoyDeck 输出、46 个原生另存结果、23 次离线插入与撤销重做、46 次对两款应用默认图表的反向编辑和 46 次原生另存后再切换到同族下一种布局。后两组额外校验所有嵌入工作簿的字节不变。GPUI 测试在 930 × 760 窗口里点击柱形布局 2，检查八项菜单、中文辅助标签、弹层关闭和单次修订。渲染测试覆盖数据表、折线数值和饼图类别。另有 XML 扩展保留、逐点标签拒绝、组合修改数据与样式、布局撤销和重做测试。

CLI 的 `edit` 脚本在选中图表后可使用下列命令。两个标题参数均可省略。

```json
{"command":"content","action":{"kind":"chart-quick-layout","layout":5,"title":"图表标题","axis_title":"坐标轴标题"}}
```

实现参考 Microsoft 的 [PowerPoint Chart.ApplyLayout](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.chart.applylayout)、[DrawingML 图表结构](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.drawing.charts.chart?view=openxml-3.0.1) 和 [数据标签](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.drawing.charts.datalabels?view=openxml-3.0.1)。布局元素组合取自上述本机对照实验。
