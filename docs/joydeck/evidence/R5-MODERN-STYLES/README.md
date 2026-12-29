# JD-503 现代图表样式与配色

2026-12-29，Windows 本机。覆盖普通二维柱形图 201、202，折线图 227，饼图 251。每种支持 10、11、13 三组主题配色。WPS 生成的 2 号 acrossLinear 配色可识别并切换到上述配色。快速布局与样式独立，切换样式不改数据及图例、标签、坐标轴的显隐。202 使用大写加粗标题和较小的大写分类标签。

## 编辑和存储

选中单个未锁定的图表，在图表设计的「全部样式」顶部选择「现代样式 · 配色」。原 48 个经典样式仍可使用。现代样式以一个编辑事务应用，支持撤销和重做。以下 CLI 动作应用于已选中的柱形图，第二个动作可切回经典样式。

```json
[
  {"command":"content","action":{"kind":"modern-chart-style","style":201,"color":13}},
  {"command":"content","action":{"kind":"chart-style","style":42}}
]
```

- 导入按图表关系定位两个独立部件，核对关系类型、内容类型、根节点命名空间、31 个样式角色、属性、调色板和亮度变换。允许属性顺序和空白差异，并识别 WPS 对 PowerPoint 字号整组舍入到 0.05 磅的情况。自定义、重复关系、不支持的类型或配色不开放切换。保留原件，不按编号推测兼容性。
- 写出保持两个部件的独立关系。保留保存只给当前图表复制并更新有变化的部件，不改共享的原图表、原工作簿和未变更的样式部件。应用支持的现代配色时经典回退为 102/2，切回 42 时当前图表不再关联两个现代部件，经典值为 142/42。另测了 .joydeck 和 .pptx 保存、重开、跨格式再编辑。
- PowerPoint 对图表各部件的显式默认属性有要求。在相同图表上逐一删减属性并重开，曾出现独立部件仍存在但读到 2/2 的现象。现为标题、图例、轴及网格、图表区和绘图区写入必要的文字或绘图默认属性。只将符合自动格式的系列或饼图数据点更新为新主题色，保留手工颜色和文字 run。完全等同原自动格式的直接设置无法与自动格式区分。
- 通过样式角色生成 DrawingML，参考微软公开的 [CT_ChartStyle](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/4019845e-6b38-47b0-88b9-c6d739e7292f)、[CT_ColorStyle](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/93087d0b-22d2-41e2-a2b7-a7bea8f18524)、[ST_ColorStyleMethodEnum](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/e26bbba2-f2aa-4465-a867-f5d99836129c) 和 [CT_ColorStyleVariation](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/cd07da0e-c5de-478d-8cc5-f345314a73c0)。使用 PowerPoint、WPS 设置样式后导出的自制图表校准各角色的参数。

## 原生应用交叉验证

在 PowerPoint 16.0 build 20625 和 WPS 演示 12.1.0.30323 分别通过 COM 打开以下全部 34 个 JoyDeck 输出，读出 ChartType、ChartStyle、ChartColor，导出幻灯片 PNG 并另存为 PPTX。

| 用例 | 份数 | 内容 |
| --- | ---: | --- |
| New | 12 | JoyDeck 新增三种图表，逐一覆盖四种样式和三种配色的全部组合 |
| MS/WPS-default | 8 | 两款应用保存的经典图表，分别改用 201、202、227、251 及配色 13 |
| MS/WPS-native | 8 | 原生现代图表切换到目标样式和配色 11，含 201 切换到 202 |
| MS/WPS-addchart2 | 2 | 原生新建的图表 201 改配色 11 |
| MS/WPS-202-201 | 2 | 从 202 改回 201 及配色 10 |
| MS/WPS-classic42 | 2 | 从 201 切换回经典样式 42 |

两款应用各 34/34 读取到预期的样式和配色。JoyDeck 对 68 份原生另存副本逐一复读，样式、配色、图表类型、分类、系列名称和数值均与输入一致。另按当前幻灯片实际引用的图表关系检查 34 份输入、68 份副本的样式部件、内容类型、ID、兼容回退及工作簿引用。22 份修改现有原生图表的输出保持原工作簿字节一致。逐例结果与输入、另存文件、导出图、工作簿的 SHA-256 见 [native.json](native.json)。数据摘要取自图表类型、分类和各系列名称、数值。

## 自动回归与边界

- `cargo xtask check joydeck` 覆盖 fmt、Clippy 和测试，1,256 项通过，1 项安装程序升级测试按原有环境要求忽略。图表专项覆盖编辑事务、错误拒绝、渲染的颜色与像素差异、12 种组合独立写出和再导入、原始关系重定位、两种保存及无法识别部件的保护。
- `python scripts/joydeck/verify-r4-r5.py` 的 25 次 CLI 调用通过。来源指纹、工程门禁与文档另行检查。
- 本次交叉验证为 Windows 上真实应用的 COM 自动化，不含逐像素一致性、其他平台或全部 Office 样式的验收。现代样式按图表类型限定，其他样式或复杂自定义样式仅保留。转换图表类型前需切回经典样式。本项不覆盖 ChartEx、三维图表、组合图和任意效果。

