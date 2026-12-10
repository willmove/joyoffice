# JoyWord 挪威语词缀重建与源库核对

从 LibreOffice 更新前的上游提交取回 Bokmål、Nynorsk 两份 ISO-8859-1 词缀。仅做维护者披露的编码转换，验证两份输出与冻结包的词缀逐字节相同。两版随附的 GPLv2 COPYING 也相同。验证器拒绝篡改任一词缀或 COPYING 后的重建。

取得 Språkbanken 2022 年原始数据库。Bokmål 冻结词表 708,615 个形式中有 617,864 个同形项。Nynorsk 540,664 个形式中有 413,725 个同形项。完整重建仍需核实晚于该数据快照的内容、手工增补和变位生成。 [Bokmål 原档](https://www.nb.no/sbfil/leksikalske_databaser/ordbank/20220201_norsk_ordbank_nob_2005.tar.gz) · [Nynorsk 发布记录](https://www.nb.no/sprakbanken/ressurskatalog/oai-nb-no-sbr-41/)

达累斯萨拉姆大学 2013 年论文描述了以 Kilinux 术语表为输入的 4,894 词干拼写检查器。这是后来的一份实现，尚未找到可以核验的数据归档。Jambo 2005 词表仍缺 TUKI、Kamusi 对应输入和下游授权。南非荷兰语仍需 PuzzleFoundry 编辑导出和 Reinier de Vos BSD 许可正文。四个包继续从原 HTTPS 获取，当前及冻结版 Windows 下载、重装、库存核对和对应 DOCX 重开通过。 [大学论文](https://commons.udsm.ac.tz/tjet/vol34/iss1/2/)

[词缀、全词形及 Windows 验证](regression.json)
