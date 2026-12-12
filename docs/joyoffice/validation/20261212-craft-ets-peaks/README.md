# 2026-12-12 ETS 趋势与经典 3D 高光复核

上一轮 fbeab487 已推送到 origin/feat/joyoffice-p0-compatibility。本轮继续沿用阶段 0 冻结版 14cbb296，并用 fbeab487 检查本轮新增差异。Excel 与 PowerPoint 为 16.0.20625.20174。原生样本和原始日志位于本机 target/craft-peak-20261212。

## JoyWord 四包来源和回退

- Chromium 固定提交的两份挪威语词表和词缀与旧包内对应四个文件的 Git blob 完全相同。取得该提交附的 CC BY 4.0 与 CLARIN PUB +BY 许可正文，确认原包许可清单缺少后者。Chromium 保留了 LibreOffice 对年度词条人工采集、词形生成和作者归属的说明，仍缺与发行词单一一对应的补录输入、生成材料和适用授权，不能据此完整放行。待审补丁与发行包继续分别记录。[Chromium 发行树](https://chromium.googlesource.com/chromium/deps/hunspell_dictionaries/+/00f6e69c905b30fdf701cdcef6a517582d7e0028) · [年度词条发布方](https://sprakradet.no/nyord-og-rettskrivingsendringer/arets-ord/)
- 对照 Chromium 的南非荷兰语词表，Git blob 与旧包不同。PuzzleFoundry 的 2024 年编辑库导出和 de Vos 的原 BSD 通知仍待取得。斯瓦希里语继续缺 Jambo 当期 TUKI、Kamusi 编辑输入和合并成果的再分发授权。[PuzzleFoundry 编辑说明](https://puzzlefoundry.com/wiki/af/AfrikaanseHunSpellToetser) · [Jambo 发行说明](https://github.com/LibreOffice/dictionaries/blob/master/sw_TZ/README_sw_TZ.txt) · [Kamusi 数据条款](https://www.kamusi.org/privacy)
- 四包已从原地址安装，由冻结版卸载并重装，再由现行版读回库存，安装文件逐个散列一致。四种语言均用 Windows 冻结版和现行版重开 DOCX。独立托管仍为 71／75。

## JoySheet ETS

复核两种日期制各 26 格独立样本与 58 格新测差异。根据末段趋势和验证窗口调整预测端点。对一部分响应型拟合，预测和公开趋势系数采用全序列趋势，历史误差统计继续使用原拟合。独立样本原有的两格趋势系数差异均已消除。

| 每种日期制 | 对照格数 | 修改前差异 | 修复 | 剩余 | 新增差异 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 旧回归矩阵 | 90,339 | 665 | 60 | 605 | 0 |
| 纠正输入区域的四组 | 6,144 | 113 | 14 | 99 | 0 |
| 上一行中的独立组 | 1,632 | 26 | 8 | 18 | 0 |
| 上轮新测组 | 1,632 | 58 | 14 | 44 | 0 |
| 本轮新增独立种子 | 1,632 | 63 | 3 | 60 | 0 |

18 格独立差异均为预测端点。上轮新测组剩 28 格预测值、3 格水平系数、1 格趋势系数和 12 格误差统计。各口径有重叠。冻结档的 1,125 格通过四向保存与重开。Windows 实测两种日期制，A74 与 Excel 一致，编辑 Q74 后通过重算、撤销、重做、保存和重开。产品检查通过 1,550 项、格式与严格 Clippy。

## JoyDeck 高光与来源

用 PowerPoint 原生栅格复核七种颜色下的经典塑料与金属。对同时有灯组倾斜和反向滚转的亮部进行压缩，保留低强度高光和单轴样本的行为。

| 原生对照 | 平均 RGB 绝对差 | 最大通道差 |
| --- | ---: | ---: |
| 第二组颜色，经典塑料 | 33.787 → 32.642 | 153 → 134 |
| 第二组颜色，经典金属 | 34.193 → 32.702 | 153 → 146 |
| 新样本，经典塑料 | 39.397 → 38.492 | 161 → 161 |
| 新样本，经典金属 | 34.478 → 33.302 | 154 → 154 |

第一组 162 页和第二组固定灯组 81 页与修改前候选逐像素一致。第二组抽测的斜面边带像素结果一致。新样本中最坏像素差仍待校准。

PowerPoint 16 回存 55 页并用修改前后版本重开。两个经典材质样本用阶段 0 冻结版读回结构一致，嵌入 3D 文稿仍可走冻结版海报回退，其 GLB 和 PNG 文件在回退另存中逐字节保留。五路 PPTX 保留另存和重新生成的解包部件与修改前一致。Windows 桌面从回存的 27 页文稿验证添加页、撤销重做、保存与重开，原 27 页的 XML 部件完整保留。产品检查通过 1,131 项、格式、严格 Clippy、来源与依赖检查。

Seahash 4.1.0 的精确发行提交已在 Redox 官方仓库核对。发行归档去除 Cargo 打包时生成的文件后，14 个源文件的 Git blob 全部匹配，该树没有独立许可正文。mac 的精确上游树仍未发现独立许可正文。Pathfinder 的发行提交 a5e98fac00f433fe2ff4b2135383d82491b8bfc5，经官方 Git 对象与树 API 查找均返回 404，仍以已验证的同内容源树和两份上游许可正文为证据。[Seahash 精确发行提交](https://gitlab.redox-os.org/redox-os/seahash/-/commit/94b632aeac099031c373599313d5b5f0acbbaec0) · [Pathfinder 锁定依赖记录](../../../joysheet/third-party/pathfinder_geometry/0.5.1/SOURCE.json)
