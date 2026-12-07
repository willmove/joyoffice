# JoyWord 语言包原始发行档案复核

沿用冻结版 `14cbb296`。本轮四个现有语言包均通过原上游 HTTPS 下载安装、库存读回、Windows 桌面 DOCX 打开、冻结版删除重装及当前版再次读回。独立托管为 71／75 包。以下四包的发行材料仍有缺项，托管切换及切换后回退待补验。

## 挪威语

用挪威语委员会发布的 12 份年度新词原始附件复核上一轮残余。将附件中的直接文本命中与根据词干和词尾推测的屈折匹配分别计数。

| 语言包 | 复核数 | 附件文本直接命中 | 可能的屈折匹配 | 尚无匹配 |
| --- | ---: | ---: | ---: | ---: |
| Bokmål | 265 | 18 | 53 | 194 |
| Nynorsk | 267 | 19 | 50 | 198 |

年度附件补到了去年的网页摘要未列出的词形。附录命中只能说明来源线索，仍需核对发行时使用的名单、生成步骤和对应的许可。另检索了挪威移民局出版的两种书面语地名及国民称谓表，未补到剩余项目。 [年度新词和附件](https://sprakradet.no/nyord-og-rettskrivingsendringer/arets-ord/) · [2023 年完整附件](https://sprakradet.no/wp-content/uploads/arets-ord-2023-ti-pa-topp-lista-med-omtaler.pdf) · [移民局语言指南](https://sprakradet.no/wp-content/uploads/UDIs-sprakprofil.pdf#page=40) · [维护者说明](https://marc.info/?l=libreoffice&m=178740232707974&w=2)

## 南非荷兰语和斯瓦希里语

- **南非荷兰语**。核对 Reinier de Vos 发布的 130,086 个原始词形和 92,883 个 Ispell 词头，其中分别有 69,471 和 66,026 个字符串见于冻结词表。原项目的两份发行说明未提供 BSD 正文。现有归属记录来自下游 MySpell 说明，PuzzleFoundry 当期编辑库及原 BSD 正文仍待取得。 [Ispell 作者文件](https://sourceforge.net/projects/afrikaansispellsupport/files/) · [LibreOffice 的历史归属说明](https://sources.debian.org/src/libreoffice-dictionaries/1%3A5.2.5-1/dictionaries/af_ZA/README_af_ZA.txt)
- **斯瓦希里语**。取得 Apache OpenOffice 扩展目录的 2008 和 2011 年归档并验证发布散列。两份归档的坦桑尼亚词表、词缀和随包 Jambo 说明均与冻结包逐字节一致。两个扩展的许可证文件只说明词表来源及各词表适用其自带许可，未提供 TUKI 或 Kamusi 的授权。找到 Jambo 作者 2004 年公布的 KamusiTZ 0.1 资料及 2005 年的搜索页快照，仍未取得镜像数据导出或允许组合词库再分发的授权。 [OpenOffice 发行历史](https://extensions.openoffice.org/en/project/swahili-dictionary.html) · [KamusiTZ 作者公告](https://lists.debian.org/debian-i18n/2004/11/msg00021.html) · [2005 镜像快照](https://web.archive.org/web/20050214140232/http://www.kilinux.org:80/kiblog/kamusi/)
