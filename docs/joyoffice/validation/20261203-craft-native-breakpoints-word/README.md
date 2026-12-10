# JoyWord 历史词库和授权复核

冻结基线为 14cbb296，产品对照为 e94e5877。复核了 OpenOffice 历史发行的四份可编辑词表、词缀和原始通知，以及 Jambo 合并词表的发行记录。

| 语言包 | 本轮原件 | 待补证据 |
| --- | --- | --- |
| sw | Githeko 2004 年发行包对词表明确使用 LGPL，附 LGPL 2.1 正文，覆盖冻结词库 48,249 个词条。Jambo 9D 的 67,900 个词条与冻结版逐字节一致。 | Jambo 扩编时纳入的 TUKI、Kamusi 输入版本及适用的再分发授权。 |
| af | OpenOffice 历史发行包比对出 86,124 个同形词条。维护方记录了 Reinier de Vos 的 BSD 来源。 | PuzzleFoundry 2024 年编辑输入及继承词缀的原始 BSD 通知正文。 |
| nb | 补取 Spell-Norwegian 2.0.7 词表、词缀及 GPL 通知，确认了旧支系。 | 合并各来源后仍有 1,036 个冻结词条缺直接来源证据。 |
| nn | 补取同一发行代的词表、词缀及 GPL 通知。 | 合并各来源后仍有 1,029 个冻结词条缺直接来源证据。 |

Githeko 早期词表的 LGPL 声明和对应正文具有明确范围。Jambo 的说明与词缀头继续声明 LGPL，包内通用 GPL 2.0 正文本身未确认合并词表已按 LGPL 的转换条款改用 GPL。Kamusi 当前公布的是非商业再使用条款，无法据此确认 Jambo 当期贡献的许可范围。四包因此仍待核验，独立托管为 63／75 包。[Githeko 原发行通知](https://ftp.gwdg.de/pub/openoffice.archived/contrib/dictionaries/README_sw_KE.txt) · [Jambo 原始发行包](https://web.archive.org/web/20051217214421id_/http://www.o.ne.tz:80/download/jambo_sw_spellchecker_9dec.tar.gz) · [Kamusi 数据许可](https://www.kamusi.org/privacy) · [PuzzleFoundry 的编辑说明](https://puzzlefoundry.com/wiki/af/AfrikaanseHunSpellToetser)

四包分别执行原 HTTPS 下载、冻结版卸载重装、摘要和库存读回，以及新旧 Windows 应用打开对应语言的 DOCX。冻结版首测曾出现启动栈溢出，独立重跑通过。

[原件指纹和回退台账](regression.json)
