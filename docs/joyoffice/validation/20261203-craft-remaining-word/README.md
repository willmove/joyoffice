# JoyWord 四包来源、许可和切换验证

## 挪威语 Bokmål 与 Nynorsk

补回维护者 2026 年 8 月的公开许可声明和词表编辑说明。声明对其 LibreOffice 贡献给出 MPL 2.0／LGPL 3.0 或更新版本双许可。作者在 3.0 发布说明中另提到从国家名称表生成词形，以及补收 Språkrådet 年度新词。Språkbanken 的 2014 年公开国家名称表与年度词条合计新核对 Bokmål 8 个、Nynorsk 10 个词形。其余 999、1,004 个现版词形仍待追溯直接来源。 [作者许可声明](https://www.mail-archive.com/libreoffice@lists.freedesktop.org/msg371948.html) · [3.0 发布说明](https://www.mail-archive.com/libreoffice@lists.freedesktop.org/msg371926.html) · [国家名称表与许可](https://www.nb.no/sprakbanken/ressurskatalog/oai-nb-no-sbr-6/) · [年度新词](https://sprakradet.no/nyord-og-rettskrivingsendringer/arets-ord/)

取回 LibreOffice Gerrit 209984 第 4 版公开待审补丁，核对 Git 对象与散列。Bokmål 400,421 条、Nynorsk 297,880 条编辑词条及原 ISO-8859-1 词缀均已取得。两种语言各测试 2,048 个共同词元，全部保留。各另测 2,048 个需由词缀重新生成的现版词形，候选各漏识别 63 个。该补丁为 3.1 配方，Gerrit 仍待审。第三方数据归属与配方来源继续按各自原声明追踪。 [候选编辑补丁](https://gerrit.libreoffice.org/c/dictionaries/+/209984/4) · [冻结词库导入](https://github.com/LibreOffice/dictionaries/commit/32b006a2c22a4ac7e8ed3f03346f7b3d85a970a4)

## 南非荷兰语与斯瓦希里语

南非荷兰语继续缺 PuzzleFoundry 冻结包对应的编辑快照和 Reinier de Vos 原 BSD 通知。Kamusi 项目作者发布的 2008 静态词表附非商业再分发条款，并要求用于词处理器校对等组合产品时取得书面许可。2008 归档晚于 Jambo 使用的 2005 输入。TUKI 和 Kamusi 的对应输入及实际下游授权仍待补证。 [PuzzleFoundry 编辑流程](https://puzzlefoundry.com/wiki/af/WoordeboekeRedigeer) · [Kamusi 静态发布与条款](https://www.researchgate.net/publication/301217742_2008_English-Swahili_Kamusi_Project_Wordlist_for_Free_Non-Commercial_Use) · [Jambo 来源说明](https://github.com/LibreOffice/dictionaries/blob/master/sw_TZ/README_sw_TZ.txt)

## Windows 下载与旧版回退

四包均通过原 HTTPS 下载、当前版库存读回、由冻结版卸载并重装，以及两版的对应 DOCX 打开。候选词形兼容和发布证据待齐备，四包继续通过既有发行源下载，独立托管总数为 63／75。

[散列、词形测试和 Windows 记录](regression.json)
