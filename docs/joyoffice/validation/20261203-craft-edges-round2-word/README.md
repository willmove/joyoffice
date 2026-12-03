# JoyWord 编辑源固定与完整回退

新增编辑源复核脚本，以首轮记录中的原件散列固定南非荷兰语和两份挪威语输入。重新验证三份词表覆盖率和冻结归档身份。负向测试分别改动词缀及两份挪威语 TSV 的一个字节，脚本均拒绝修改后的原件。

按卑尔根发布方的资源声明核对 CLARIN_PUB-BY，适用于其两份修订词表及署名条件。完整挪威语包还包含手工增补和派生变位。TUKI 与 Kamusi 缺少 Jambo 对应版本的源词表和下游许可。另核对同名机构的 Sanifu 项目，尚无可复核的公开数据包。 [CLARIN 条款](https://www.kielipankki.fi/support/clarin-eula/) · [Sanifu 项目](https://kamusi.or.tz/en-us/projects)

用当前和冻结版交叉重装 75 包，复核 569 个文件和 276 个许可文件。四个待审包复跑原 HTTPS 下载、Windows 打开对应语言 DOCX、卸载和旧版重装。独立托管为 63／75。

[复核和旧版回退](regression.json)
