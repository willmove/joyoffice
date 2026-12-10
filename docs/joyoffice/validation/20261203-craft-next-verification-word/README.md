# JoyWord 语言包发布来源与回退

从发布方重新下载 Bokmål 和 Nynorsk 的 CLARINO 词表，SHA-256 与已审快照逐字节一致。两份元数据均标明 CLARIN_PUB-BY。许可正文允许按原样或经修改后使用并要求署名。LibreOffice 待审候选仍使用原维护者发布的编辑词表与词缀，词表补齐脚本增加发布方 TSV 输入和带连字符、句点的词形。 [Bokmål 发布](https://hdl.handle.net/11509/152) · [Nynorsk 发布](https://hdl.handle.net/11509/151) · [CLARIN PUB +BY 许可](https://www.kielipankki.fi/wp-content/uploads/CLARIN_PUB_BY_en.html) · [候选来源](https://gerrit.libreoffice.org/c/dictionaries/+/209984/4)

| 语言 | 冻结版识别的语料词形 | 本次补回带标点词形 | 候选漏识别 |
| --- | ---: | ---: | ---: |
| Bokmål | 708,615 | 2,010 | 0 |
| Nynorsk | 540,664 | 2,155 | 0 |

Windows 本机从回环发布索引下载两个候选。冻结版读回候选库存，然后用原 HTTPS 包覆盖恢复。四个原包分别在当前和冻结 Windows 桌面运行下载、重装、库存核对和对应 DOCX 重开。

南非荷兰语的 LibreOffice 2024 导入和斯瓦希里语的 2012 路径迁移记录均能下载与冻结包字节完全相同的词缀和词表。南非荷兰语仍缺 PuzzleFoundry 2024 编辑材料与 Reinier de Vos 原 BSD 通知。斯瓦希里语仍缺 Jambo 2005 实际使用的 TUKI、Kamusi 输入及组合产品再分发授权。两种挪威语仍需补证现版部分手工词条和生成输入的对应来源。公开独立托管为 63／75 包。 [南非荷兰语导入](https://github.com/LibreOffice/dictionaries/commit/892f0f402cf8347aa3273f774365c094c310cf1b) · [斯瓦希里语历史导入](https://github.com/LibreOffice/dictionaries/commit/a4473e06b56bfe35187e302754f6baaa8d75e54f) · [Jambo 说明](https://github.com/LibreOffice/dictionaries/blob/master/sw_TZ/README_sw_TZ.txt)

[来源散列、兼容性和 Windows 回退记录](regression.json)
