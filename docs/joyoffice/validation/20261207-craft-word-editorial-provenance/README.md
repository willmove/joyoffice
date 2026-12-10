# JoyWord 四个语言包编辑源和授权续验

冻结版 `14cbb296`。独立托管维持 71／75。四个待核验包使用原上游 HTTPS 归档通过 Windows 安装、档案指纹验证、库存读回和对应语言 DOCX 打开。冻结版删除后重装和当前版库存再次读回均通过。待托管切换后另验新旧地址的回退。

## 挪威语源材料

重新取得维护者的 3.1 待审编辑补丁，第 4 版 Git 对象 `ee8a3c73e3fa2bc06ab721f86f487616aa323ff2`。把上轮的 59／52 条线索和余下 135／146 个词形与补丁逐项对照。Bokmål 全部 194 个、Nynorsk 全部 198 个都在编辑词表直接出现，3.0 发行、3.1 原候选和本地 3.1 补齐候选均接受全部测试词形。补丁仍待审，维护者于 8 月 31 日公开允许其本人对 LibreOffice 的贡献采用 MPL 2.0／LGPL 3.0 或更新版双许可。第三方词表须沿用自己的授权与署名要求。 [3.1 编辑补丁](https://gerrit.libreoffice.org/c/dictionaries/+/209984/4) · [3.0 发行说明](https://github.com/LibreOffice/dictionaries/blob/32b006a2c22a4ac7e8ed3f03346f7b3d85a970a4/no/README_NO.txt) · [维护者原始许可声明](https://marc.info/?l=libreoffice&m=178817775303480&w=2)

| 独立文本复核 | Bokmål | Nynorsk |
| --- | ---: | ---: |
| 上轮未匹配 | 135 | 146 |
| 语言委员会原文直接命中 | 3 | 3 |
| 有词根、屈折或称谓线索 | 24 | 22 |
| 仍缺独立的原始输入归属 | 108 | 121 |

年度词档案以可兼容 Unicode 连字的方式重读，找到 `forskerflyktning`／`forskarflyktning` 及其复数、`griskflasjon` 等直接匹配。称谓 `belarusser`、`bhutaneser` 有公开原词，候选屈折仍需维护者的采集清单和生成记录。词形已在同一维护者的编辑补丁确认，独立的贡献者归属和源版本仍待补证。 [2023 年词档](https://sprakradet.no/wp-content/uploads/arets-ord-2023-ti-pa-topp-lista-med-omtaler.pdf#page=3) · [2025 年词档](https://sprakradet.no/wp-content/uploads/Arets-ord-2025-omtaler.pdf#page=4) · [丹麦词典称谓](https://www.ordnet.dk/ddo/ordbog/belaruser?def_id=98004552&entry_id=49002626) · [挪威语原词例证](https://www.normisjon.no/content/uploads/sites/12/2024/04/Arsrapport-2023-Oppdaert-12-4-24.pdf#page=7)

## 南非荷兰语和斯瓦希里语

- **南非荷兰语**。复核 2024 维护者发行提交及所链接的审查。提交只交付词表、词缀和扩展描述，既有版权说明归属 2024 年维护者及早期 Ispell 贡献者。当前缺项仍是 PuzzleFoundry 当期的编辑导出和 Reinier de Vos 原 BSD 许可正文。 [2024 发行提交](https://github.com/LibreOffice/dictionaries/commit/892f0f402cf8347aa3273f774365c094c310cf1b) · [编辑方公开说明](https://puzzlefoundry.com/wiki/af/AfrikaanseHunSpellToetser) · [历史归属说明](https://gimli.documentfoundation.org/share/readme/LICENSE.html)
- **斯瓦希里语**。2006 年同期研究确认了 Jambo 使用 KiliNux 收集的网络语料，并记载当时未向其他研究人员发布该语料。当前有与冻结版同字节的 2005 合并词表，仍缺原编译输入、TUKI 与 Kamusi 再分发授权及原包 LGPL 声明与 GPL v2 正文之间的澄清。 [2006 年同期研究](https://www.cs.brandeis.edu/~marc/misc/proceedings/lrec-2006/workshops/W03/african_languages.pdf#page=9) · [Jambo 原始包](https://web.archive.org/web/20051217214421/http://www.o.ne.tz:80/download/jambo_sw_spellchecker_9dec.tar.gz) · [Kamusi 权利条款](https://kamusi.org/privacy)
