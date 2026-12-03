# JoyDeck 共享不足时保存完整恢复模型

冻结基线为 14cbb296，产品对照为 407b3a58。原生项目优先写可在 64 MiB 内保存的共享恢复数据。共享不足时，完整原模型使用单独的 64 MiB 预算，外层项目最多 192 MiB，普通成员仍受原有单项和总量限制。只有完整恢复模型能使用新增空间。

用原生 Office 地图和具有不同图表 XML 字节的两份模型构建验证样本。运行原生保存入口得到约 90.2 MB 的项目，恢复模型和原始 PPTX 逐字节一致。Windows 桌面随后增页、撤销重做、另存为原生项目及独立重开通过，六段现有图表 XML 保持一致。

另存 PPTX 并经 PowerPoint 16 回存，完整地图和显式色标两份样本均通过。旧阅读器可打开导出的 PPTX，超过 64 MiB 的原生项目需当前版。

按 Windows 桌面、CLI 实际编译输入重新匹配来源台账，另巡查 Windows、macOS、Linux x64 和 Linux ARM64 的正常及构建依赖。四个平台均未引入独立 Craft 包。Windows 构建仍引用带 DeckCraft 来源记录的第一方代码，分类记录在审计中。

[Windows、PowerPoint 和来源审计](regression.json)
