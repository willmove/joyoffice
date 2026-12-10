# JoyWord 四个语言包编辑源及发行许可复核

沿用冻结版 `14cbb296`。以四个现有上游 HTTPS 归档复测，当前版校验散列、安装、库存读回和 Windows 桌面打开 DOCX 通过。冻结版从相同上游重新安装并打开 DOCX，当前版再次读回库存通过。独立托管为 71／75。四包的核验缺项见下表及说明。

## 挪威语

| 语言包 | 本轮逐项复核 | 丹麦语国民称谓原表直接命中 | 可能的称谓屈折匹配 | 其他年度词根线索 | 暂无线索 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Bokmål | 194 | 5 | 50 | 4 | 135 |
| Nynorsk | 198 | 1 | 49 | 2 | 146 |

原表直接命中、候选屈折和其他词根线索说明了字符串或词根重合。比如 `armeniers` 和 `armeniarane` 一类候选需要生成规则才能确认。发行维护者提及过收集地名及类似列表。两包仍需当期编辑名单、生成规则及对应的许可，才能确认这些词形的发行来源。 [丹麦语言委员会国名与国民称谓表](https://sproget.dk/sprogviden/ordlister/lande-og-nationaliteter/) · [挪威语委员会年度新词档案](https://sprakradet.no/nyord-og-rettskrivingsendringer/arets-ord/) · [维护者原始说明](https://marc.info/?l=libreoffice&m=178740232707974&w=2)

## 南非荷兰语

Translate.org.za 的 2006 年 1 月 17 日编辑包含 14 份 `.in` 输入，归档 SHA-256 为 `2fc3d0aefe8c6f05eb2d6d9fff5eaa18e2e08739321292f73f4c68de44f9cab0`。同日的 MySpell 发行词典有 125,471 个词头，其中 86,124 个与冻结包一致。编译包随附文档记录 de Vos 材料采用 BSD，仍需确认所指版本的许可正文和 PuzzleFoundry 2024 年编辑源及再分发条款。 [Translate.org.za 编辑包](https://sourceforge.net/projects/translate/files/OldFiles/wordlist-af-20060117.zip/download) · [Translate.org.za 编译包](https://sourceforge.net/projects/translate/files/OldFiles/myspell-af_ZA-20060117.zip/download)

## 斯瓦希里语

取得 KiliNux 2005 年 Jambo 9D 原始归档，SHA-256 为 `b3010408f156886ba78b8a6979cf334fb9cfde07503be17b1225bf1ac9aac60d`。该包名为 `sw_KE.dic` 的文件与 2008、2011 年扩展及冻结版的 `sw_TZ.dic` 逐字节一致，词典 SHA-256 为 `e17d7c89fc5479198692d73aef8c23edd20d441347311a79befd67f79be62c28`。词缀规则一致，只有文件名和版权行措辞两处注释修改。Jambo OpenOffice 在当时的版本需要以 `sw_KE` 命名安装，这也见于开发团队后续论文。 [Jambo 9D 归档](https://web.archive.org/web/20051217214421/http://www.o.ne.tz:80/download/jambo_sw_spellchecker_9dec.tar.gz) · [OpenOffice 扩展](https://extensions.openoffice.org/en/project/swahili-dictionary.html) · [坦桑尼亚大学原论文](https://tjet.udsm.ac.tz/index.php/tjet/article/download/455/401#page=23)

原包 README 将 Jambo 标为 LGPL，并归属 TUKI 18,327 项、Kamusi 15,418 项。词缀版权声明也给出 LGPL，独立 LICENSE 文件采用 GPL v2。Kamusi 权利方公开的 2008 年导出采用 CC BY-NC-SA 3.0，仍需补到 2005 年用于 Jambo 的输入与再分发授权，以及 TUKI 同期的输入和授权。原归档随附规则和合并词表，分来源编辑输入及合并脚本等待补齐。 [Kamusi 权利方发布的词表](https://www.researchgate.net/publication/301217742_2008_English-Swahili_Kamusi_Project_Wordlist_for_Free_Non-Commercial_Use) · [Kamusi 权利条款](https://kamusi.org/privacy)
