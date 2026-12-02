# JoyWord 语言包与 JoySheet 查找、ETS 验收

Windows 基线使用 2026-11-24 的 14cbb296，开工候选为 a5c9c724。桌面和 CLI 均在独立测试配置下运行。参与验证的 Office 为 Microsoft Excel 16.0.20625.20142。

## JoyWord

| 语言包 | 本轮证据与发行状态 |
| --- | --- |
| et | Jaak Pruulmann 的 20030606 源归档含 Latin-9 MySpell 文件，拼写文件与固定档案逐字节一致。源包附 EKI 原始许可及通知请求。另附原包 MIT 断词通知。已组装本地发布候选。 |
| vi | 作者仓库的两个固定提交提供可直接编辑的词表和词缀，拼写文件和用 1.0.45 扩展号填充的通知均与固定档案一致。对应源、GPLv2 许可和 Aspell 祖先归档齐备。已组装本地发布候选。 |
| hi | 源代码重建完全匹配词表、词缀和 COPYING。作者扩展通知指定 GPLv3，现有包声明为 GPL-2.0-or-later，发布前需校正发行声明。 |
| af | 取得 Reinier de Vos 的原始词缀和构建说明，仍需确认适用的 BSD 正文和 PuzzleFoundry 2024 编辑源。 |
| de、de-at、de-ch | 已核对各地区原作者 Frami 归档和通知。三组相对 igerman98 的首选补充词表和生成材料仍待核实。 |
| ko | 取得两次 LibreOffice 下游变更，仍需匹配 2023 年的 NIKL 输入。 |
| nb、nn | 追溯到语言资源库的两套 Ordbanken 目录。仍需确定生成输入和 Språkrådet 补充词的发行条款。 |
| pt-pt | 取得 Natura 两个早期 Hunspell 版本及作者通知，仍需匹配实际发行版本和 BSD 条款。 |
| sw | 原 Jambo 说明列明输入，TUKI 和 Kamusi 的对应材料和许可仍待核对。 |
| ta | 找到固定词缀的早期谱系，GPL 与 MPL 的具体适用文件仍待确认。 |

逐包核对 13 个归档和 49 条固定来源。发布候选使用原归档字节，可运行仓库脚本复现 3 个语言包的拼写文件。生产索引目前仍有 62 个已托管包，2 个新候选已分别通过本地安装、原发布地址回退，以及冻结版库存读回和卸载。75 个既有归档另完成冻结版与候选版交叉安装、卸载和中断库存恢复。75 个包的 1,499 条校对探针与开工版一致，2,324 条冻结语料和 30 条土耳其语定向探针亦复跑。Windows 桌面用中文路径 DOCX 调出审阅建议，替换两个词后撤销、重做并在新进程读回保存结果。

[逐包取证及校验和](language-pack-review.json) · [源对照脚本](../../../../scripts/joyword/verify-language-pack-sources.py) · [爱沙尼亚源归档](https://deb.debian.org/debian/pool/main/i/ispell-et/) · [越南语作者仓库](https://github.com/1ec5/hunspell-vi) · [印地语作者仓库](https://github.com/Shreeshrii/hindi-hunspell)

## JoySheet

- 两种日期制各重算原 245 条及扩展 132 条查找用例。每种日期制的五条原差异中，有四条是 XLOOKUP 和 XMATCH 在近似线性搜索中过滤了其他值类型。另一条是回归脚本用 L1 做写出标记，覆盖了水平查找范围中的数字键。标记移出查找区后，在原样本验证 INDEX 与 XLOOKUP 组合为 204。候选的 754 条结果全部与 Excel 16 一致。
- ETS 置信区间使用基于创新权重的独立方差实现，复跑每种日期制 416 条主表公式和 1,125 条带噪语料，在现有容差内与开工候选一致。冻结版和候选版各写一次，两个版本分别读回，四套样本共 16 次读回结果符合对应版本。相对冻结版的旧差异仍按版本记录。
- Windows 桌面打开 1904 日期制工作簿，驱动实际编辑、重算、撤销、重做及保存，新进程读回后检查日期制和原件指纹。

机器结果、Office 保存副本和本地发布候选位于工作树的 target/craft-followup/round1。
