# JD-307 中文富文本跨文稿粘贴

2026-12-26 在 Windows 上复核了 JoyDeck 内部富文本的画布和原位粘贴路径。此处只记录内部格式，外部 HTML、RTF 和完整 Office 对象交换另行验收。

## 问题与行为

此前从原位文字选区复制时会把文字和样式一并写入 `joydeck-text` 元数据。原位粘贴会读取这份数据，空白画布只识别内部对象，随后落到纯文字插入，导致粗体、东亚字体和网页链接丢失。用 `35df4f3a` 的 CLI 对下述两个样本执行旧画布回退命令 `insert-text`，源文字的两段格式变成一段，`bold` 和 `link` 均为空。这一步只复现了回退命令，不涉及系统剪贴板。

现在空白画布与原位编辑共用同一份受限元数据。空白画布新建可编辑文本框。选中表格单元格但尚未进入文字编辑时，仍使用原有 TSV 网格粘贴。不同会话即使碰巧具有相同的页 ID，也不能把源文稿内部跳转绑定到目标文稿。同一编辑会话的多个视图仍能保留有效的页内链接。

选区引用的嵌入式项目符号图片和文字填充图片可以随片段传输。目标文稿按媒体类型和实际字节复用资源，给不同内容分配新 ID。原位编辑通过带有原文校验的编辑命令一次提交文字和资源。旧格式缺少图片、来源不明且无法解析图片、图片数据不匹配或复制超出 1 MiB 元数据上限时，拒绝相应操作。大图片可通过复制整个受支持对象传输。

## 对比方法

1. 分别打开[源文稿](../R3-CLIPBOARD-LINKS/scoped-source.pptx)和[目标文稿](../R3-CLIPBOARD-LINKS/scoped-destination.pptx)的副本。两份文件的第 2 页模型 ID 都是 11，但页面内容不同。
2. 在源文稿第 1 页选择 ID 为 2 的文本框，进入文字编辑并全选复制。首段文字 `Linked source` 为粗体，点击和悬停动作均指向该文稿第 2 页。` Web` 有独立网页链接。
3. 在目标文稿空白画布粘贴。第一页从两个文本框变为三个，新增文本框显示 `Linked source Web`。粗体和网页链接保留，内部点击和悬停动作移除。检查一次撤销和一次重做，再保存并重开。
4. 对中文、表情、宋体、粗斜体、网页链接及图片项目符号组合，分别检查 `.joydeck` 和 `.pptx` 的重开结果。对同 ID 不同字节的两张图片，核对原图与粘贴后的图片均未被替换。

## 自动回归

本次对引擎、壳层和 GPUI 运行联合回归，共 212 项通过，0 失败，0 忽略。其中两份 PPTX 的跨文稿测试保留了粗体和独立网页链接，剥离了源文稿页内动作。中文样本保留宋体、粗斜体、表情，两个输出格式重开后的项目符号图片与输入字节一致。

| 用例 | 范围 |
| --- | --- |
| `joydeck-engine/tests/clipboard_text.rs` | 同一会话、跨会话、无来源标记的旧数据、重用的媒体 ID、表格单元格原位插入、资源撤销与重做 |
| `joydeck-shell/tests/clipboard_roundtrip.rs` | 两份已有 PPTX 样本、中文与图片项目符号、原生与公开格式实际落盘重开 |
| `joydeck-ui-gpui/src/inline_text/clipboard/tests.rs` | 真实 GPUI `ClipboardItem` 的内存编解码、画布选择路径、表格 TSV 分流与限额拒绝 |

```sh
cargo test --locked -p joydeck-engine -p joydeck-shell -p joydeck-ui-gpui
cargo clippy --locked -p joydeck-engine -p joydeck-shell -p joydeck-ui-gpui --all-targets -- -D warnings
cargo fmt --check -p joydeck-engine -p joydeck-shell -p joydeck-ui-gpui
python scripts/joydeck/check_sources.py
python scripts/check_gates.py
python scripts/check_docs.py
```

内存测试不读写操作系统剪贴板。另在 Windows x64 上用两个独立 JoyDeck 进程，通过系统剪贴板将原位文字粘贴到空白画布。两个文字片段、粗体和网页链接通过 PPTX 保存与独立 XML 核对，指向源页的动作未跨进程传播。[集成记录](../../../joyoffice/validation/20261226-061/README.md) 说明操作步骤。第三方软件、macOS、Linux 和 Wayland 的系统剪贴板行为仍待验证。
