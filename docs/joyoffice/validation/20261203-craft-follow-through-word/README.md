# JoyWord 四个待核验语言包的来源复核

Språkbanken 2026 年 9 月 15 日发布了 Bokmål 和 Nynorsk 的全词形表，目录标注 CC BY。词形审核工具现可读取这两份发布 ZIP 并记录散列。发布晚于冻结词表的 2026 年 8 月导入，因此作为词形来源旁证。整包仍需追溯实际生成输入、规则和许可通知。 [Bokmål 数据与许可](https://data.norge.no/nb/datasets/cb7ac132-60a4-39f8-84ee-fd8cac1a1cb0/norsk-ordbank-bokmal-2005) · [Nynorsk 发布目录](https://www.nb.no/sprakbanken/) · [Nynorsk 全词形归档](https://www.nb.no/sbfil/norsk_ordbank/20260915_norsk_ordbank_nno.zip)

| 与冻结词表比对 | Bokmål | Nynorsk |
| --- | ---: | ---: |
| 冻结词形 | 708,615 | 540,664 |
| 2022 或 2026 年 Ordbank 词形匹配 | 625,153 | 420,268 |
| 以其他已记录来源为基准，2026 年版额外匹配 | 29 | 15 |
| 合并已核对来源后仍待追溯的词形 | 1,007 | 1,014 |

PuzzleFoundry 的构建说明记录了编辑词库向拼写词表的批量导出，编辑需要指定角色。南非荷兰语仍缺冻结包对应的编辑快照和 Reinier de Vos BSD 许可原件。斯瓦希里语仍缺 Jambo 当年实际使用的 TUKI、Kamusi 输入及下游再分发授权。 [南非荷兰语构建说明](https://puzzlefoundry.com/wiki/af/AfrikaanseHunSpellToetser) · [编辑流程](https://puzzlefoundry.com/wiki/af/WoordeboekeRedigeer) · [后续 Kilinux 拼写项目](https://commons.udsm.ac.tz/tjet/vol34/iss1/2/)

四个待核验包均通过 Windows 下的原始 HTTPS 下载、冻结版移除重装、现版库存读回，以及冻结版和现版的 DOCX 打开。四包的托管切换待发布证据齐备，目前独立托管为 63／75。

发行索引的 75 项与原始目录逐项复核。另以荷兰语包验证独立主源安装、主源缺失时的旧源回退，以及双源散列不符时拒绝安装。

[来源散列、覆盖和 Windows 验证](regression.json)
