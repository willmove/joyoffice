# JoyWord 四个语言包的正式发行词表核验

冻结版 `14cbb296`。独立托管为 71／75。四包原上游 HTTPS 下载、归档散列、库存读回、对应语言 DOCX 打开、冻结版卸载并重新安装均通过。独立地址的兼容性验收待切换后执行。

## 挪威语

确认 LibreOffice 3.0 正式发行提交 `32b006a2c22a4ac7e8ed3f03346f7b3d85a970a4` 两种拼写词表与冻结包内词表逐字节相同。Bokmål 词表有 708,615 项，SHA-256 为 `aadaf9ea6b437b4edada54a2084e1c8dc00029addc6dfb4e15637f8e798dacc1`。Nynorsk 词表有 540,664 项，SHA-256 为 `9173f6b9e943cea8e3a2097b7c1cd67e09a0839cb85dfaad9114d7fc2c313c81`。复核时发布库主分支仍提供同一词表。 [LibreOffice 3.0 发行提交](https://github.com/LibreOffice/dictionaries/commit/32b006a2c22a4ac7e8ed3f03346f7b3d85a970a4) · [发行说明](https://github.com/LibreOffice/dictionaries/blob/32b006a2c22a4ac7e8ed3f03346f7b3d85a970a4/no/README_NO.txt)

Bokmål 的 `duvln`、`duvlne`、`duvlr` 和 Nynorsk 的 `spanaranes`、`spanarars`、`spanarens`、`spanars` 全部出现在正式词表和已归档的 3.1 编辑补丁。正式词表归属已核实。仍需维护者提供这些词形所用的独立第三方词单、版本及对应许可。 [3.1 编辑审查](https://gerrit.libreoffice.org/c/dictionaries/+/209984/4)

## 南非荷兰语和斯瓦希里语

- **南非荷兰语**。核对冻结包包含的早期版权说明、LibreOffice 发行词缀的 LGPL 声明及维护方的编辑流程。PuzzleFoundry 的批准提交进入中心词库，编辑访问需要维护方授予角色。尚缺 2024 年对应批次的编辑导出和 Reinier de Vos 原 BSD 通知。 [LibreOffice 发行文件](https://github.com/LibreOffice/dictionaries/tree/892f0f402cf8347aa3273f774365c094c310cf1b/af_ZA) · [维护方编辑流程](https://puzzlefoundry.com/wiki/af/WoordeboekeRedigeer)
- **斯瓦希里语**。复核 TUKI 数字版版权说明及 Kamusi 作者的后续静态发布条款。Kamusi 条款明确将词处理器拼写检查列入须事先书面许可的组合用途。公开发布副本有助于核对词汇，Jambo 2005 采用的 TUKI、Kamusi 实际输入和两方再分发授权仍缺。原包 LGPL 说明和 GPL 正文之间的差异待发行方澄清。 [TUKI 版权页](https://swahili-dictionary.com/english-swahili/copy_copy) · [Kamusi 作者发布说明](https://www.researchgate.net/publication/301217742_2008_English-Swahili_Kamusi_Project_Wordlist_for_Free_Non-Commercial_Use) · [Jambo 来源说明](https://github.com/LibreOffice/dictionaries/blob/master/sw_TZ/README_sw_TZ.txt)
