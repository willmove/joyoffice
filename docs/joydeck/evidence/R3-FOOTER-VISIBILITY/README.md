# JD-305: explicit layout/master header-footer visibility

## 2026-12-29 Windows 版页脚继承与显示

「插入 → 页眉和页脚」保留补建、更新和清空文字的入口，另增当前页和全稿的显示、隐藏操作。只影响已有页脚，缺失页不会自动添加，隐藏不会删除文字。操作后可撤销、重做，未选中的页脚保留各自格式。需要彻底移除信息时，不能将隐藏当作删除。

- 补建页脚时区分三种状态。标准母版或版式中不存在 `p:hf` 时，沿用模板的页脚占位符。存在 `p:hf` 但省略 `ftr` 时按默认启用处理。无法识别、重复、旧原生文稿无分类，或任一层显式关闭时均拒绝补建。版式和母版必须各有唯一可用页脚，且不能存在冲突的占位符索引。模板标记、附加部件和关系不会复制到幻灯片。
- 新页脚沿用版式索引，按类型找到母版页脚。先验证版式或母版的有效几何，幻灯片不写入局部位置覆盖。关闭「显示母版图形」不会禁用页脚。标题页与节标题页遇到 `showSpecialPlsOnTitleSld="0"` 时保守拒绝补建，保持已有对象现状。
- 显隐仅修改 `p:cNvPr/@hidden`。支持多段文字、不同语言和空文字。原有「更新」和「清空」仍限定普通可见文字。组内、锁定或不支持的页脚无法安全变更时，中止整个操作。单次最多变更 256 个对象。隐藏后清除该对象的选中状态，保留其余选区。
- schema 2 的 `set-footer-visibility` 必须指定 `visible`，省略 `all` 时作用于当前页。`add-missing-footer-text`、`add-all-missing-footer-text`、`set-existing-footer-text` 和显隐命令都可由 `engine.commands` 查询。旧的 `design.headerFooter` 字符串命令不因此变为可执行。

### 对照依据与边界

用 Microsoft PowerPoint 16.0 和 WPS 演示 12.1 在 Windows 上分别生成两张「标题和文本」幻灯片。第 1 页页脚为「研发中心 · 内部资料」，第 2 页无页脚。两份文稿的相应母版和版式都没有 `p:hf`。版式页脚索引是 11，没有局部位置，母版页脚索引为 3。PowerPoint 将页脚文字拆成三个语言片段，WPS 使用一个片段。WPS 模板带有 `KSO_WM_` 标签，保留在原部件。

两款软件在原生页脚对话框对应的 `HeadersFooters.Footer.Visible` 关闭后不再写出该页脚占位符。JoyDeck 为保留逐页文字与格式，采用对象隐藏。第三方应用中页脚复选框状态与对象实际显示状态需分别核对。此项未涵盖页眉、日期和页码开关、组合页脚、复杂模板、所有平台或完整 JD-305 验收。

格式依据见 Microsoft 的 [页脚属性默认值](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.presentation.headerfooter.footer?view=openxml-3.0.1)、[对象显隐](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.presentation.nonvisualdrawingproperties.hidden?view=openxml-2.8.1)、[标题页设置](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/5cc61456-aa4e-4c48-a115-3efed3e57d95)和[母版图形](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.slide.displaymastershapes)说明。

### 自动验证

Windows x64 执行 `cargo xtask build joydeck`，model、engine、pptx、shell、ui-gpui 五个 crate 的 414 项测试通过。运行 `scripts/joydeck/verify-r1-registry.py` 核对 CLI、Control 和 MCP 的 32 条类型化编辑命令，历史 329 条 ID 保持独立统计。

对上面两个原生样本分别运行 `joydeck-cli edit`。每个来源六次保存，另有一次预期拒绝。使用 ZIP 和 XML 独立读取页脚占位符、显隐、语言分段、几何覆盖，并核实母版、版式、标签部件字节不变。用 `joydeck-cli render --all` 分别渲染无页脚基线、有页脚基线及六个输出，共 32 张 PNG，逐页比较 SHA-256。

| 场景 | 结果 |
| --- | --- |
| 当前页隐藏 → 撤销 → 重做 → 保存 | 第 1 页对象保留全部文字片段，隐藏后两页渲染均与无页脚基线一致 |
| 重开隐藏稿并显示 | 两页渲染恢复到有页脚基线 |
| 在有页脚基线上补建全部缺失页脚 | 第 1 页原文保留，第 2 页新增「第二页新增」 |
| 全稿隐藏后另存，再重开并全稿显示 | 全隐稿与无页脚基线一致，显示后与补建稿一致 |
| 在无页脚基线上补建当前页 | 仅第 1 页出现「项目报告」，第 2 页保持原字节 |
| 对隐藏稿重复补建 | 明确拒绝，未生成目标文件 |

以上比较的是 JoyDeck 对原生输入和另存输出的读回。Office 实际窗口中的最终显示需另验。

## 历史基线

2026-11-06. Follow-up to the footer preflight in PR #147. This slice preserves metadata; footer creation and the dialog remain open.

Previously, otherwise identical PPTX files containing `p:hf ftr="0"` and `p:hf ftr="1"` imported into equal models. The source-preserving save retained the original layout XML, but a native-format round trip or fresh PPTX export lost the flags. Layout and master models now retain recognized `dt`, `ftr`, `hdr`, and `sldNum` attributes as optional booleans. Empty elements remain distinct from absent/unrecognized elements; omitted attributes are not eagerly filled. Old native documents without the new optional field remain readable through the existing serde defaults.

The attribute semantics come from Microsoft's [Open XML HeaderFooter reference](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.presentation.headerfooter?view=openxml-3.0.1). This implementation does not resolve inheritance, change rendering, or authorize missing-footer creation. It recognizes the conventional `p:hf` element with the Transitional PresentationML namespace. Alternate prefixes/namespaces, duplicate elements, unknown attributes/children, and invalid values remain unclassified. Unknown XML is retained by the existing source-preserving save path; this change does not add arbitrary unknown-XML support to fresh export.

Regression coverage verifies opposite flags produce different models, all four master flags and layout overrides survive native serialization and fresh PPTX export/import, and unrelated slide edits preserve both recognized and unrecognized layout XML byte-for-byte. No test creates a missing footer.

Local validation:

- `cargo test --locked -p joydeck-model -p joydeck-pptx`: 164 passed. After strengthening unknown-XML preservation coverage, PPTX tests rerun: 66 passed.
- `cargo test --locked -p joydeck-engine -p joydeck-shell -p joydeck-format`: 142 passed.
- Strict all-target Clippy for model, PPTX, engine, shell, and the JoyDeck application passed (Linux with `RUST_FONTCONFIG_DLOPEN=1`).
- Formatting, imported-source records (291 files), repository gates (1452 Rust files), and documentation checks passed.

No real-window/device acceptance was performed. Safe footer creation still requires an explicit inheritance/eligibility rule and command/undo tests before UI work. Release license-source gaps are unaffected.
