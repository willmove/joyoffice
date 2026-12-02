# JoyWord 和 JoySheet 自研替换第二轮回归

## JoyWord

区域词典的字符集声明、旧码页和 UTF-8 词表中的单字节词缀标志由 JoyWord 的解码器读取。Windows 桌面用 ISO-8859-9 土耳其语词典完成两次校对替换，并验证撤销、重做、保存和新进程重开。

冻结语料的 75 个语言包共 1,499 个探针与上一版一致，另有 2,324 个冻结试点探针和三版本土耳其语顺序检查。全部 75 包安装、跨版本回装和中断恢复通过。

德国、奥地利、瑞士三套 Frami 拼写文件通过逐字节重建。本地候选随包附作者的可编辑词表和词缀、原始 GPL 通知、igerman98 源和下游差异。三套候选均完成冻结版库存互读、上游回退、旧版回装及 Windows 桌面重开。早期生成工作流仍待追溯。两轮共为 11 个待核验语言包中的 6 个准备本地候选，生产独立托管索引包含 62 个包。

- 韩语词表和词缀可从 LibreOffice 基础版本及两次作者补丁复原。仍需匹配 NIKL 原始输入和现有 GPLv3 声明的变更出处。[韩语词典作者仓库](https://github.com/spellcheck-ko/hunspell-dict-ko)
- 两个挪威语包都取得 2022 原始完整词形、2018–2024 增补词表和配套通知，仍需还原合并与变形规则，并核实单独收录的 Språkrådet 年度词语。[Bokmål 增补](https://repo.clarino.uib.no/xmlui/handle/11509/152) · [Nynorsk 增补](https://repo.clarino.uib.no/xmlui/handle/11509/151)
- 南非荷兰语仍需补齐 PuzzleFoundry 的 2024 年编辑源和适用原件。斯瓦希里语仍需确定 2005 年数据来源的再发行权限。[Kamusi 当前数据许可](https://www.kamusi.org/privacy)

[逐包来源与文件指纹](round2-language-pack-review.json) · [拼写与 Windows 验收记录](round2-word-regression.json)

## JoySheet

短季节模型加入能跟随水平变化、同时约束趋势修正的平滑候选，两种日期制各 38 个近期统计结果均与 Excel 16 一致，修复各 12 条。原有 1,125 条归档结果在两种日期制各剩 100 条。四到六点独立样本各修复 107 条，第二轮新取的各 336 条季节样本没有新增差异，仍有各 33 条既存差异。

在 Windows 桌面分别按 1900 和 1904 日期制打开 Excel 工作簿，编辑后重算、撤销重做、保存及新进程重开均通过。冻结版和本版互读双方保存的归档测试工作簿。详情见 [ETS 回归](round2-ets-regression.json)。
