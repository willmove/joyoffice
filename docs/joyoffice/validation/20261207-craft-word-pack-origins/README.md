# JoyWord 四包发行来源复核

冻结基线为 `14cbb296`。独立托管仍为 71／75 包。四个待核包在 0.4.0 Windows 桌面安装、库存读回和打开 DOCX 通过。冻结版删除后按原上游重新下载，再由当前版读回同一库存，原始归档和解包成员的散列均一致。此项验证覆盖现有上游回装。独立托管切换后的故障回退待发行条件齐备后实测。

## 两种挪威语

复核了 Bokmål 的 326 个和 Nynorsk 的 335 个剩余词形。追加核对挪威语委员会八份年度新词原文及相关正文，用词形逐字匹配，并将可能的屈折匹配单独记录。

| 语言包 | 本轮复核 | 官方文章原文命中 | 推导可能的屈折匹配 | 尚无匹配 |
| --- | ---: | ---: | ---: | ---: |
| Bokmål | 326 | 13 | 48 | 265 |
| Nynorsk | 335 | 17 | 51 | 267 |

LibreOffice Gerrit 记录确认提交合入及审阅，提交附件仍缺复原当期词表所需的完整输入和处理记录。年度新词证据可用于辅助追溯，精确发行来源和许可仍需覆盖原始增补。 [Gerrit 审阅](https://gerrit.libreoffice.org/c/dictionaries/+/209468) · [维护者说明](https://marc.info/?l=libreoffice&m=178740232707974&w=2) · [挪威语委员会年度新词](https://sprakradet.no/nyord-og-rettskrivingsendringer/arets-ord/)

## 南非荷兰语和斯瓦希里语

- **南非荷兰语**。复核 Kris van der Merwe 提交的 2024 Hunspell 词表、词缀和通知。词表、词缀均与冻结包逐字节一致。2024 词缀原件明示贡献适用 LGPL 2.1 或后续版本，历史通知另列 Dwayne Bailey 与 Reinier de Vos 的来源。仍需 PuzzleFoundry 当期编辑库导出，以及原 Ispell BSD 授权正文。 [LibreOffice 原始提交](https://github.com/LibreOffice/dictionaries/commit/892f0f402cf8347aa3273f774365c094c310cf1b) · [PuzzleFoundry 编辑流程](https://puzzlefoundry.com/wiki/af/WoordeboekeRedigeer) · [Ispell 作者归档](https://sourceforge.net/projects/afrikaansispellsupport/files/)
- **斯瓦希里语**。复核冻结包的词表、词缀与两份许可文件，并核对 Jambo 1.1 发布者对 TUKI 和 Kamusi 的列名。TUKI 历史归档要求书面许可，Kamusi 当前公开条款含非商业限制。尚缺当年用于 Jambo 的原始输入和允许组合词库再分发的授权原件。 [Jambo 发布说明](https://github.com/LibreOffice/dictionaries/blob/master/sw_TZ/README_sw_TZ.txt) · [TUKI 历史归档索引](https://sites.google.com/site/pcvtzkamusi/home) · [Kamusi 当前条款](https://kamusi.org/privacy)
