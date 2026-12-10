# JoyDeck 图表分箱与地图色标第二轮回归

冻结基线为 14cbb296，产品对照为 535dea63。直方图与帕累托共享分箱，保留区间闭合方向、上下溢出箱和定宽／定数设置。帕累托按频数排序并计算累计占比。离线地图图块与图例使用图表定义的两个或三个颜色，原地理缓存按包数据保留。[ChartEx 分箱规范](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/2e5dfc5a-d3b7-4390-bc00-188a2fefcb3a) · [ChartEx 模式](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/e2723b0a-9120-42a5-bd11-c252ccb13c1e)

PowerPoint 16.0.20625.20142 实测九份文件，包括三份原样保留另存、三份从未改动模型重新生成演示包，以及另外三份修改图表标题和数据后重新写出图表部件。均通过 PowerPoint 回存重开，核对图表类型、定宽或定数、闭合方向、上下溢出、地图配色、地图原地理缓存和嵌入工作簿。冻结版与候选版均重开。读取公共模型字段一致，候选版另有新增的分箱或色标字段。

带显式数值或百分比色标断点的测试文件在 PowerPoint 16 打开时报错。保留另存逐字节保留这些未知属性。重建已编辑的地图图表部件时，使用数据范围和默认中点绘制色标。经 PowerPoint 回存验证，三色与地理缓存均保留。离线预览仍以区域图块绘制。

Windows 桌面分别打开直方图、帕累托和区域地图，均通过增页、撤销重做、保存及新进程重开。17 份阶段 3 原始样本完成 234 次读回和 100 次写出，与前一轮的 50 对解压部件完全一致。

[包关系、PowerPoint 回存与 Windows 台账](regression.json)
