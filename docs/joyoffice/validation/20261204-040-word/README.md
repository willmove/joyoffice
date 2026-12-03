# JoyWord 0.4.0 语言包验收

冻结基线为 `14cbb296`。用当前 Windows 0.4.0 和冻结版复核独立下载、旧上游回退、库存互读、重装及 DOCX 重开。

德国、奥地利、瑞士三个 Frami 包附作者 OXT、可编辑的词表和词缀、许可通知、igerman98 源和生成脚本、精确下游修改及重建校验工具。三套完整拼写对经重建与冻结归档逐字节一致。葡萄牙语核验了同日 Natura 的 Hunspell 与 Jspell 可编辑材料和断词许可。泰米尔语核对了 Thamizha 的 GPL/MPL 历史通知、Chromium 快照与 LibreOffice 精确编辑材料，采用有对应正文本的 MPL 1.1，并保留 MIT 断词许可。五包的主下载切换到独立托管，旧下载仍使用原有散列。托管数为 71／75。[公开发布物、对应源和许可审计](https://github.com/willmove/joyoffice/releases/tag/joyword-language-packs-10) · [Frami 原发布](https://extensions.openoffice.org/de/project/german-de-de-frami-dictionaries.html) · [Natura 原发布目录](https://natura.di.uminho.pt/download/sources/Dictionaries/hunspell/)

以下四包通过现有上游下载安装及 Windows 重开，并继续使用原地址。

- **Bokmål 和 Nynorsk**。继 2022 年完整形态数据后，核验 2026 年 9 月 National Library of Norway 公布的 CC BY 4.0 版本。在冻结词表中分别追加核对到 7,289 和 6,543 个原先未覆盖的词形。两份正式完整词形数据合计仍有 83,462 和 120,396 个冻结词形未覆盖。后续需核对冻结版本生成输入、CLARINO 增补和手工收录的词语。新资料能说明词形出现于独立来源，尚不足以复原当期发行。[Bokmål 数据和授权](https://data.norge.no/en/datasets/cb7ac132-60a4-39f8-84ee-fd8cac1a1cb0/norsk-ordbank-bokmal-2005) · [挪威语库发行来源说明](https://github.com/LibreOffice/dictionaries/blob/32b006a2c22a4ac7e8ed3f03346f7b3d85a970a4/no/README_NO.txt) · [发布方资源目录](https://www.nb.no/sprakbanken/)
- **南非荷兰语**。Chromium 固定版本保留了早期可编辑拼写对及 Reinier de Vos 原 Ispell 的 BSD 归属说明。它覆盖冻结词表的 87,192 个词形，另 13,501 个未匹配，词缀也有差异。PuzzleFoundry 2024 年的编辑导出和用于再分发的完整许可原件仍待取得。[Chromium 早期可编辑目录](https://chromium.googlesource.com/chromium/deps/hunspell_dictionaries/+/6dd1387ccee1affcb2f6b2a6bd559c8c2cec0e2c/af_ZA/) · [PuzzleFoundry 编辑记录](https://puzzlefoundry.com/wiki/af/AfrikaanseHunSpellToetser)
- **斯瓦希里语**。沿用 Jambo 对 TUKI、Kamusi 来源的记录，现有公开材料仍无法确认 2005 年两个输入的再分发授权。[Jambo 发行通知](https://github.com/LibreOffice/dictionaries/blob/master/sw_TZ/README_sw_TZ.txt) · [Kamusi 当前条款](https://kamusi.org/privacy)
