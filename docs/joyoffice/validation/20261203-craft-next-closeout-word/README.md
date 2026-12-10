# JoyWord 挪威语候选词形修复和发布核对

两种挪威语候选原先分别漏识别 63 个抽测词形，全部能在挪威国家图书馆发布的 2022 年 Ordbank 全词形表直接找到。生成器只补充现版接受、公共 Ordbank 收录且候选仍拒绝的词形。Bokmål 补 10,847 个，Nynorsk 补 7,155 个，候选词缀和原词元附带的标识保留。 [Bokmål 公共词库](https://www.nb.no/sprakbanken/ressurskatalog/oai-nb-no-sbr-5/) · [Nynorsk 公共词库](https://www.nb.no/sprakbanken/ressurskatalog/oai-nb-no-sbr-41/)

| 校对复验 | Bokmål | Nynorsk |
| --- | ---: | ---: |
| Ordbank 词形补齐范围 | 302,761 | 239,353 |
| 原 63 个漏识别词形，修复后仍漏 | 0 | 0 |
| 冻结版认可的纯字母词形 | 696,133 | 533,341 |
| 修复候选相对冻结版的纯字母漏识别 | 0 | 0 |

本轮 Windows 的 DOCX 校对复现了各 63 项并在修复后归零，故意拼错的对照词仍被标出。回环服务器试装修复包，冻结版读取候选库存，恢复原索引后由冻结版卸载并重新从原 HTTPS 安装。四个在线包均复验了旧源及桌面回退。

南非荷兰语原 Ispell 目录确认了 Reinier de Vos 的发布线索，仍缺原 BSD 正文和 PuzzleFoundry 冻结版本的编辑导出。斯瓦希里语仍缺 2005 年 TUKI、Kamusi 输入及组合产品授权。挪威语修复候选仍待完整发行来源核验，已通过的词形测试记录在下方，独立托管仍为 63／75。 [Ispell 发布目录](https://www.cs.hmc.edu/~geoff/ispell-dictionaries.html) · [PuzzleFoundry 编辑流程](https://puzzlefoundry.com/wiki/af/WoordeboekeRedigeer) · [Jambo 原发行说明](https://github.com/LibreOffice/dictionaries/blob/master/sw_TZ/README_sw_TZ.txt)

[词形、安装与旧版回退证据](regression.json)
