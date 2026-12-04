# JoyWord 四个语言包的源材料和发行核验

冻结基线为 `14cbb296`。独立托管为 71／75 包。下列四包继续用冻结索引的原上游，发行门槛仍缺对应编辑材料或授权。

| 语言包 | 核验结果 | 发行缺项 |
| --- | --- | --- |
| 挪威语 Bokmål | 与 LibreOffice 更新前词表核对补证 82,415 个先前无来源匹配的词形，CLARINO 补证 40 个。541 条词缀规则经编码规范化后对应一致。 | 仍需当期原始增补输入、生成规则与适用的许可通知。 |
| 挪威语 Nynorsk | 与更新前词表核对补证 119,356 个词形，CLARINO 补证 26 个。427 条词缀规则经编码规范化后对应一致。 | 仍需当期原始增补输入、生成规则与适用的许可通知。 |
| 南非荷兰语 | 取得 Reinier de Vos 的 Ispell 原始可编辑词缀和作者说明，确认 Nieuwoudt 词表与生成流程。PuzzleFoundry 说明确认后续 Hunspell 由编辑库批处理产出。 | 缺 Ispell 原 BSD 通知及 PuzzleFoundry 2024 对应批次的编辑导出和再分发授权原件。 |
| 斯瓦希里语 | 取得 Beretta 保存的 TUKI 双向网页归档及其另行制作的可编辑 RTF。TUKI 网页保留书面许可要求。Jambo 的通知另列了 Kamusi。 | 缺 Jambo 当期实际使用的 TUKI 与 Kamusi 编辑输入，以及允许再分发组合产品的授权。 |

挪威语逐词核对使用 LibreOffice 固定更新提交的父版本 `f2ff99058268502bdcf4cad25c1ca2935ad8aa7d`。父版本的 334,167／234,326 个词形均见于冻结词表。挪威语委员会的地名和国民称谓可解释剩余词形的主要模式。按出处复现可能的屈折形式并查阅年度新词页后，仍分别有 326／335 个词形未找到匹配。该比较用于追溯来源，准确复建仍需发行作者的输入与处理记录。[LibreOffice 发布提交](https://github.com/LibreOffice/dictionaries/commit/32b006a2c22a4ac7e8ed3f03346f7b3d85a970a4) · [作者发布说明](https://marc.info/?l=libreoffice&m=178740232707974&w=2) · [挪威语委员会地名与国民称谓](https://sprakradet.no/stedsnavn-og-navn-pa-statsorgan/navnelister-norsk-skrivemate/utanlandske-stadnamn-navn-pa-stater-og-sprak-transkripsjon/utanlandske-stadnamn/) · [年度新词](https://sprakradet.no/nyord-og-rettskrivingsendringer/arets-ord/)

南非荷兰语的原词缀 SHA-256 为 `1535d9842d4680f64061c89d2456c32c1e45a70e3af639740f047be27a9d27cd`。TUKI 归档 SHA-256 为 `a658af0790593bb0b0169b28c61e406f210bf4fd8fdea22e1f5700eabf956276`，归档内 48 个 HTML 页含版权或许可标记。[Ispell 作者归档](https://sourceforge.net/projects/afrikaansispellsupport/files/) · [PuzzleFoundry 构建说明](https://puzzlefoundry.com/wiki/af/AfrikaanseHunSpellToetser) · [Beretta 归档索引](https://sites.google.com/site/pcvtzkamusi/home) · [Jambo 发行通知](https://github.com/LibreOffice/dictionaries/blob/master/sw_TZ/README_sw_TZ.txt)

## Windows 安装和回装

四包均使用 JoyWord 0.4.0 从原上游经 HTTPS 安装，读取库存并以相应语言的 DOCX 在桌面打开。冻结版删除后重新下载，验证归档散列、许可字段和解包文件，随后当前版再次读取同一库存。两版各打开 4 份文档，源 DOCX 散列一致。独立托管切换和切换后的回退验收仍待补证。
