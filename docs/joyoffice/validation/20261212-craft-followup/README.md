# 2026-12-12 Craft 替换跟进

阶段 0 冻结提交为 14cbb296，修改前对照为 004b027f。Windows 实测使用本机构建，Excel 与 PowerPoint 均为 16.0.20625.20174。上一轮三个提交已推送到 origin/feat/joyoffice-p0-compatibility。原生样本和测试日志保存在本机 target/craft-followup-20261212。

## JoyWord 语言包

| 语言包 | 核验结果与缺件 |
| --- | --- |
| nb、nn | Gerrit 209468 的 32b006a2 已合入，核验发行字典、词缀和说明。提供词元与原词缀的 Gerrit 209984 当前修订 ee8a3c73 仍待审，尚缺可对应到实际发行词单中第三方增补的原始来源与适用许可。 |
| af | Gerrit 163265 和 LibreOffice 892f0f40 对应 2024 发布，变更包含词表、词缀和描述。PuzzleFoundry 说明编辑库与批处理流程，尚缺该批次编辑导出和 Reinier de Vos 原始 BSD 通知。 |
| sw | Jambo 发行说明列有 TUKI 和 Kamusi。达累斯萨拉姆大学目录可用于定位 TUKI 词典版次，Kamusi 当前公开数据条款带非商业限制。仍缺 Jambo 采用的两份编辑输入和覆盖其合并产物的再分发授权。 |

四包均从当前原地址安装，冻结版卸载并重装，现行版库存读回。7／9／9／5 个安装文件的散列一致，两个版本的 Windows 桌面均重开一页原语言 DOCX。发行索引仍有 71 个独立托管包。四包需取得上述证据后才进入切换验收。

[挪威语发行变更](https://gerrit.libreoffice.org/c/dictionaries/+/209468) · [挪威语待审编辑源](https://gerrit.libreoffice.org/c/dictionaries/+/209984) · [南非荷兰语发布](https://github.com/LibreOffice/dictionaries/commit/892f0f402cf8347aa3273f774365c094c310cf1b) · [PuzzleFoundry 编辑说明](https://puzzlefoundry.com/wiki/af/AfrikaanseHunSpellToetser) · [Jambo 发行说明](https://github.com/LibreOffice/dictionaries/blob/master/sw_TZ/README_sw_TZ.txt) · [TUKI 词典目录](https://www.udsm.ac.tz/institute-kiswahili-studies/centre-kiswahili-grammar-and-dictionary) · [Kamusi 公开数据条款](https://www.kamusi.org/privacy)

## JoySheet

### ETS

46 格独立差异涉及两个预测端点，2 格涉及趋势系数。根据拟合趋势、验证段和末段变化选择是否沿用递推端点。本批两个日期制得到相同的逐格分类和结果。

| 每种日期制 | 对照单元格 | 修改前差异 | 修复 | 剩余 | 新增差异 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 旧回归矩阵 | 90,339 | 669 | 4 | 665 | 0 |
| 纠正输入区域的四组 | 6,144 | 147 | 34 | 113 | 0 |
| 上一行中的独立组 | 1,632 | 48 | 22 | 26 | 0 |
| 本轮另起种子的保留组 | 1,632 | 58 | 0 | 58 | 0 |

26 格独立差异包括 24 个预测端点和 2 个趋势系数。各口径的差异数不相加。对 1,125 格归档矩阵复验候选／冻结四向重开。Windows 打开两种日期制的独立工作簿，A11 与 Excel 原始缓存一致，编辑 Q11 后通过重算、撤销、重做和保存重开。

### 数据条

保留 XLSX 旧式和 x14 的长度、方向、轴位、轴色、边框、负值颜色和自动上下限。桌面和打印调用同一套数据条几何。对 Excel 16 原生产物验证 17%／76% 长度、中轴、从右到左、隐藏值、实心填充、边框、负值填充及负值边框，Excel 回存后在 Windows JoySheet 编辑并保存重开，保留颜色和属性。冻结版读回公式值时保留其已有 x14 属性警告。产品检查通过 1,549 项并通过格式和严格 Clippy。[MS-XLSX 数据条定义](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-xlsx/88c5ca0a-3a34-4fad-8c91-fdb4550d3fe1)

## JoyDeck

经典塑料和金属的高光现在从摄像机坐标变换到灯组坐标。旋转场景组合已测的高光响应和通用灯照，减少另一组颜色下的过亮。斜面法线使用同一响应，继续区分平面法线和边带法线。

| PowerPoint 16 样本 | 第一组 RGB 平均绝对误差 | 第二组 RGB 平均绝对误差 |
| --- | ---: | ---: |
| 经典塑料，独立灯组旋转 | 51.90 → 24.12 | 44.13 → 33.79 |
| 经典金属，独立灯组旋转 | 51.34 → 23.39 | 37.01 → 34.19 |
| 斜面边带，独立灯组旋转 | 43.26 → 24.94 | 46.16 → 41.10 |
| 斜面边带，固定灯组 | 42.77 → 22.50 | 45.52 → 42.99 |

两组共 324 页，以每页八个中心点测高光和灯组。边带各取 864 个像素测斜面。两组固定灯组的无斜面样本保持上一版结果。第二组旋转样本平均误差下降，最坏像素差仍升高，后续需补校这些尖锐高光。

七路 PPTX 保留另存或重新生成的解包部件与修改前一致。PowerPoint 16 回存 82 页，含保留另存、重新生成和嵌入 3D，修改前后版本均能重开。阶段 0 冻结版通过海报回退重开 3D，回退另存保留原 GLB 和 PNG 字节。Windows 桌面打开 PowerPoint 回存的 27 页斜面样本，验证添加页、撤销、重做、保存和新进程重开，27 个原幻灯片部件不变。JoyDeck 产品检查通过 1,130 项、格式、严格 Clippy、来源指纹和依赖检查。

Windows validation 构建的编译输入中，桌面 99 个、CLI 96 个 Rust 文件带 DeckCraft 历史来源记录，两端均包含渲染器 22 个、PPTX 16 个、图元 8 个。斜面和光照文件的改写指纹已记录。从锁定依赖树确认 mac 经 HTML 栈、seahash 经 GPUI、pathfinder_geometry 经 Linux 字体链仍可达。三个发行归档与 Cargo.lock 散列一致，归档内均未找到独立许可文件。mac 和 seahash 的独立上游许可原件、Pathfinder 发行标注的精确提交仍待补证。macOS Metal 与 UOS Vulkan 未在本轮实测。[既有依赖许可和上游匹配树记录](../20261127-craft-stage5-deck-followup/README.md)
