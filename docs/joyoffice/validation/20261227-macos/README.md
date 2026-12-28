# JoyOffice 在 macOS 上的验证记录

2026-12-27，Mac mini，Apple M4，24 GiB，macOS 27.2.1（26B131）arm64，单屏 1×。开发基线 `9adb320a`，Rust 1.100.1。标签页、恢复、界面和性能使用 0.6.1 正式发布包。系统输入、C6 修复和 Excel 导出使用本地开发构建。各 JSON 保留对应程序的 SHA-256。

以下是本机自动操作、系统窗口截图和独立文件读回。操作只针对测试进程和隔离的配置、文档副本。系统拼音、WindowServer 显示时间都有实机记录。物理键盘延迟、真人读屏、双屏和其他系统的人工验收仍开放。

## 标签页、关闭和异常退出恢复

SUITE-07 在 0.6.1 复验。三个产品均从默认独立窗口进入设置，开启多标签页，重启并同时传入两个文件，确认只有一个文档窗口。用 Control+Tab 在 A 和 B 之间切换，分别修改，取消关闭未保存的文档，再保存并关闭。关闭开关后，新建文档使用另一窗口。开关改变后已有文档仍可用。

| 产品 | 交互和独立读回 |
| --- | --- |
| JoyWord | A.docx 的修改保留在后台。B.md 取消关闭后仍可编辑。保存 B 并关闭，再保存 A。A 正文以“77合作协议”开头，B 的 UTF-8 文件与预期逐字节相同。重开两个标签页后关闭开关，新建时得到第二个窗口。 |
| JoyDeck | 两份同源单页 PPTX 分别增至 3 页和 2 页。保存 A 后 B 仍有未保存标记。B 取消后重新选择保存并关闭。独立解析 presentation.xml 和 python-pptx 读回页数，关闭开关后新进程打开两份得到两个窗口。 |
| JoySheet | [两份均已修改](sheet-tabs.png)。保存 A 后 B 仍有未保存标记，B 取消关闭后再次保存并关闭。独立读工作表 XML 和新进程双窗口的辅助功能树，A 的 F3 为 88，B 为 77。 |

[六份文件摘要与内容](tab-files.json)。这次覆盖通常的独立文档窗口，不覆盖同一文档多视图、跨显示器拖动或全部焦点组合。

另取每种产品上表中 A 的两份相同副本，在两个标签页分别编辑，确认两份均有未保存标记。Word 的测试配置设为每分钟恢复，等待 65 秒，另外两款等待 10 秒。以 SIGKILL 结束各自的测试进程，使用同一测试配置空启动。恢复后比对六份源文件均与各自最初副本逐字节相同。

| 产品 | 恢复入口与结果 |
| --- | --- |
| JoyWord | 在空文档及新建标签页分别点“恢复最新副本”。两份快照的正文与恢复后 AXTextArea 一致，分别为 [88877 开头](word-restored1.png) 和 [77777 开头](word-restored2.png)。 |
| JoyDeck | 在“文件 → 信息 → 恢复未保存文稿”分别选[修订 2 和 1](deck-recover.png)。恢复到两个标签页，缩略图和状态栏为 [5 页](deck-recoveredA.png) 和 [4 页](deck-recoveredB.png)，CLI 单独读取两个 .joydeck 快照也为 5 和 4。 |
| JoySheet | 先用启动面板，再用“设置 → 恢复其他会话的副本”。两份独立工作簿 F4 为 [888](sheet-restored1.png) 和 [777](sheet-restored2.png)，与两个恢复 JSON 相符。 |

恢复入口逐一取回副本，未测恢复中再次崩溃、恢复另存失败、旧日志转换或整套窗口布局自动复原。Sheet 两个副本都显示 Recovered.json，Deck 两个标签均为“演示文稿1”，需按内容辨认。

## 系统拼音和编辑

[输入脚本](../../../../scripts/verify_macos_native_pilots.py)使用系统简体拼音 `com.apple.inputmethod.SCIM.ITABC`，发送拼音按键，检查系统候选窗、选择“中文”、用 Escape 取消第二次组合，验证单步撤销和重做。运行后还原原输入源。

- [Word 记录](ime-word.json)和[候选窗](ime-word.png)。用系统另存面板依次取消、拒绝错误的 .txt 扩展名、重试含中文和空格的 .docx，普通保存继续写入副本。核对原件摘要和新进程正文。系统按键模拟首次未能调出另存面板，改用前台测试进程专属的 CGEvent 投递两个保存快捷键，重新跑通。
- [Deck 记录](ime-deck.json)和[备注输入](ime-deck.png)。Tab 提交，检查 PPTX 备注 XML、原件摘要和新进程读回。
- [Sheet 记录](ime-sheet.json)和[字符串公式](ime-sheet.png)。直接输入与 Tab 提交、单元格及公式栏引用行号、引号内选词、单行拼音、独立 XLSX 公式和缓存、新进程重开均通过。
- Word 的 Markdown 在排版页面修改标题，在[分栏源码预览](word-preview.png)把公式改为 `x+27`、Mermaid 节点改为 Alpha7，应用并保存后[重开](word-reopened.png)。本轮未验鼠标原位对象编辑。新增[回归](../../../../crates/joyword-shell/src/markdown.rs)覆盖下划线、字号、字体和居中，确认需要复核时不能覆盖原稿，撤销后可保存并保留注释与 CRLF。另见[操作指南](../../../joyword/guide/text-exchange.md)。

## 跨进程系统剪贴板

0.6.1 在同一产品的两个独立进程、窗口与配置间使用 Command+C 和 Command+V。操作前保存原剪贴板，结束时还原。

- [Word 粘贴结果](word-paste.png)。在 A.docx 中全选并复制，在另一进程的空白文档粘贴。系统辅助功能正文与来源一致，“撤销”后为空、“重做”后恢复。源文件摘要和原进程正文未变化。
- [Deck 保存与重开记录](deck-paste.json)。源端通过受版本保护的编辑命令分别选中一个 2 × 2 表格、一张图片和一个粗体文本框，另一进程的目标页为空。每次使用系统剪贴板粘贴后，撤销和重做均与对应对象列表相符。另存 PPTX，用 python-pptx 核对表格各格、图片字节摘要、文字和粗体，用 CLI 重开核对三个对象。两份原件未改。
- [图表复制被明确拒绝](deck-chart-copy.png)。初次探索时紧接着粘贴得到上次成功复制的文本框。复测在拒绝提示处停止，没有把旧剪贴板内容算作图表。外部 Office 对象及 HTML/RTF 跨应用互贴未验。

## JoySheet 剪贴板和 Excel 重算

原生冒烟在基线报错 `C6: expected 14, got 40.0`。arboard 3.7.0 在 macOS 写 HTML 时添加 UTF-8 文档外层。此前记录的是片段，读回后误判为外部粘贴，只留下显示值。现在按实际写出格式同时比较纯文本和 HTML，其他平台的比较不变。修复后[原生冒烟摘要](sheet-clipboard.json)共 13 项通过。粘贴后 C6 为 `=B6*2`、值 40，B6 改为 7 后 C6 为 14，重开仍有公式，另读 XLSX 验证公式及缓存。该修复还未进入已发布的 0.6.1。

[Excel 逐格差异](real-excel.json)来自本机 Excel 16.118.1，未复现历史的 16.115 环境。[复核脚本](../../../../scripts/joysheet/check-macos-excel-families.py)对四族各取 base 和 edit。先用 JoySheet CLI 以 en 参数写入 L1 并导出，核对 G 列与原规格样本。Excel 对导出副本执行完整重算并保存，再比较公式、类型、错误和结果，数值沿用各族原容差。8 份原样本摘要不变。只比较 JoySheet 写出的文件，不把未经过导出的合成输入混入统计。

| 样本 | base 相符 | edit 相符 | 差异与定位 |
| --- | ---: | ---: | --- |
| 条件聚合 | 86/104 | 86/104 | 36 格。G8–10、17、22、90–101、103 涉及通配符、大小写、比较条件和长条件。 |
| 矩阵与经典文本 | 53/59 | 53/59 | 12 格。LEN、MID、FIND、REPLACE 的补充字符计数和 CHAR(128)、CODE("€")。 |
| 现代文本和日历 | 57/59 | 57/59 | 4 格。DOLLAR 的美元与人民币符号不同。 |
| 工程与折旧 | 65/80 | 67/80 | 28 格。IMPOWER、IMSQRT 等复数结果和贝塞尔函数数值偏差。 |
| 合计 | 261/302 | 263/302 | 524/604 相符。80 个差异包含两版重复用例，不等同于 80 个不同缺陷。 |

以上为修复前的原始记录。[12 月 28 日复测](../../../joysheet/validation/20261228-excel-mac.md)保持原始样本和容差不变，604 格均与 Excel 16.118.1 重算结果相符。

## JoyDeck 实窗与导出

- 深色模式下选中文字形状、图片、表格、图表，使用辅助功能操作上下文页，核对选中状态与实窗。1420 × 900 的功能区截图包括[形状格式](deck-shape.png)、[图片格式](deck-picture.png)、[表格设计](deck-table-design.png)、[表格布局](deck-table-layout.png)、[图表设计](deck-chart-design.png)、[图表格式](deck-chart-format.png)。在 [820 × 720](deck-narrow.png) 可见滚动入口、画布、缩略图与状态栏。最初合成样本只有标题坐标、无尺寸，PowerPoint 也读出宽高为 0，截图复测使用显式宽高。
- [插入、审阅、录制归类](../../../joydeck/UI-PARITY.md)和[注册表结果](deck-registry.json)。329 个旧 ID 与 CLI、control、MCP 对照，共 28 个类型化编辑命令、24 个方法和 11 个兼容编辑命令。负面验证未改会话和原件。旧 ID 被拒绝不代表没有替代入口。
- [R6/R7 调用摘要](deck-r6-r7.json)。发布版和 Debug 各完成 35 次 CLI 调用，MCP 分别返回 45、48 次，含错误、轮询与取消。原脚本在编码仍运行时就用尽 150 次短轮询，改用 150 秒截止时间并逐步放慢查询，保留结果断言。macOS 结果不关闭 UOS 复跑项。
- [PDF 独立检查](pdf-check.json)用 pypdf 7.4.2、Poppler 26.10.0 验证[幻灯片](slides.png) 3 页、[备注](notes.png) 3 页、[三页讲义](handouts-3.png) 1 页。七页均已渲染查看。三种版式都有 3 个书签和原链接，字体带子集前缀、嵌入字节和 ToUnicode。仅备注版提取到演讲者备注。第一页 72 dpi 与 CPU 参考图同尺寸，每通道平均绝对差 1.967，脚本上限为 5。未验全字体和复杂文稿矩阵。
- [AVAssetReader](../../../../scripts/joydeck/inspect-video.swift)逐帧解码[原始视频](avfoundation-original.json) 150 帧和[导出的静态 MP4](avfoundation-export.json) 6 帧，时间戳均递增。前者含一个音轨，后者无音轨。未验音画同步、热插拔或 Windows 播放器。

## 0.6.1 正式包性能

每组 20 个样本，单位 ms，按升序取向上取整的秩，p99 在这个样本量下就是最大值。Deck 和 Sheet 使用 ScreenCaptureKit，取指定画面区域首次匹配预期像素的 WindowServer displayTime，起点包括控制命令传输。Word 的终点为会话确认或文本读回。

| 场景 | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| [Deck 媒体样本首张背景撤销与重做至呈现](measure-deck.json) | 64.57 | 78.83 | 83.25 |
| [Sheet 100 行依赖公式提交至呈现](measure-sheet-100.json) | 43.95 | 68.70 | 70.75 |
| [Sheet 100000 行依赖公式提交至呈现](measure-sheet-100000.json) | 124.47 | 149.62 | 161.96 |
| [Word 千页第 500 页插入 240 字符及撤销至会话确认](measure-word.json) | 30.49 | 31.37 | 31.64 |
| [Word 同一文档系统按键至正文读回](measure-word.json) | 27.52 | 36.56 | 55.28 |

小样本用于定位和复跑。未测真实手指到面板发光、GPU 各阶段、显存峰值，未给跨机性能合格结论。

## 发布包与更新

[0.6.0 校验记录](release-review.json)包含 3 个正式标签各 16 个产物的摘要及 18 组 GUI/CLI 指纹。GitHub 元数据的文件大小及 SHA-256 覆盖 48 个包和 48 个校验文件，各包也逐项与配套校验文件相符。三个目录分别通过[发布包检查](../../../../scripts/verify_release_assets.py)。

Windows 的 x86_64 和 aarch64 比较 ZIP 与 7zz 解出的安装器，Linux 两架构比较 ZIP、tar.gz、DEB、RPM，macOS 两架构核验 DMG 并只读挂载，比对 ZIP 和 DMG 中应用包 Contents/MacOS。对应 GUI 与 CLI 均逐字节匹配。Deck 和 Sheet 的 macOS ZIP 根目录还各有两份独立程序，与应用包内文件的完整摘要不同，另以 otool 定位的 `__TEXT,__text` 内容摘要相同。未推断其余差异原因，也未执行其他平台安装器。

[更新指引](../../RELEASE-PLATFORMS.md)和仓库 README 已说明 JoyWord 0.5.0 需手动升级一次。隔离的 0.6.0 [识别到 0.6.1 和 60 MB 包](word-updater.png)。在线更新重试出现接收响应和连接超时，未完成自动安装。另将[核验过的应用包](bundle-rollback.json)在同一个临时位置依次切换为 0.6.0、0.6.1、0.6.0，每次重启打开上表 A.docx，回退后程序与原版本摘要一致，文档摘要三次均未变化。未改系统安装位置与文件关联。正式安装升级验收仍开放。

三个 0.6.1 arm64 应用包通过 `codesign --verify --deep --strict`。[签名详情](bundle-signatures.json)均为 ad hoc，未设置 TeamIdentifier。未验证 Developer ID 发布者签名或公证。

## 依赖许可清单

按 [SBOM 收集脚本](../../../../scripts/joydeck/sbom.py)对每款应用和对应 CLI 同时选择 normal/build 依赖，离线读取当前锁文件，以 `require_license_texts=True` 逐一生成。[六个目标、三款产品的检查](license-gate.json)全部通过。当前 macOS arm64 的 Deck、Sheet、Word 分别为 497、476、540 个包，与各自 0.6.1 下载包的 dependency-licenses/index.json 条目数一致。其他目标为本 Mac 上计算的跨目标依赖图。

2026-11-06 的缺口数量已过时。block、malloc_buf 已不在当前锁文件中。[pathfinder_geometry 0.5.1](../../../joysheet/third-party/pathfinder_geometry/0.5.1/SOURCE.json)已有匹配源码树的来源记录。[mac](../../../joysheet/third-party/mac/DECLARATION.md) 和 [seahash](../../../joysheet/third-party/seahash/DECLARATION.md) 提供发布声明与标准条款。收集检查接受这些文件，但仍未找到同版本发布的独立上游正文。本轮未更改许可文件或门禁，不作合规判断。

## 自动回归

产品命令均通过格式与严格 Clippy 检查。下表分别计数，公共依赖会在不同产品中重复执行。

| 命令 | 通过 | 失败 | 忽略 |
| --- | ---: | ---: | ---: |
| `cargo xtask check joyword` | 4329 | 0 | 2 |
| `cargo xtask check joydeck --validation` | 1195 | 0 | 0 |
| `cargo xtask check joysheet --validation` | 1596 | 0 | 1 |

- Word 正常套件忽略的 27 MiB 图片测量另行通过。恢复副本 36.0 MiB，普通 JSON 36.1 MiB，两者均可读回原图片字节。未找到本机已授权的 kaiu.ttf，未用其他字体替代 DFKai-SB 轮廓用例。
- Sheet 正常套件忽略的范围重算规模测试以 release 模式单跑通过，比较 5000 与 20000 行。
- R6/R7 的独立 PDF 流程在发布包复跑得到相同报告，Debug 也通过。默认完整模式仍要求 Windows 解码器，macOS 使用 `--pdf-only`。
- Python 通用脚本 231 项中 10 项跳过，其余通过。Sheet 脚本 13 项通过，覆盖数值容差、类型变化、公式错位和 Excel 指数写法。

## 复跑入口

在仓库根目录执行。原生验证需要已解锁桌面、辅助功能和屏幕录制权限，会暂时占用输入焦点及系统剪贴板。每次使用新输出目录，Excel 须无打开的工作簿。Deck 脚本需要 Pillow、python-pptx、pypdf 和 Poppler，完整媒体解码模式另需 Windows 环境。

```sh
out=$(mktemp -d)
cargo xtask build joysheet --validation
cargo xtask build joydeck --validation
cargo xtask build joyword
python3 scripts/joysheet/smoke-native.py --binary target/debug/joysheet --output "$out/sheet"
python3 scripts/joysheet/check-macos-excel-families.py target/debug/joysheet-cli "$out/excel"
for app in word deck sheet; do
  python3 scripts/verify_macos_native_pilots.py "$app" "target/debug/joy$app" "$out/ime-$app"
done
python3 scripts/joydeck/verify-r6-r7.py --cli target/debug/joydeck-cli --evidence "$out/r67.json"
python3 scripts/joydeck/verify-delivery.py --pdf-only --verification "$out/r67.json" --evidence "$out/pdf-check.json"
```

性能复跑使用发布包内程序，观察器由 `swiftc -parse-as-library -O scripts/desktop_frames/window.swift -o "$out/observer"` 构建。参见 [Deck](../../../../scripts/joydeck/measure-presentation.py)、[Sheet](../../../../scripts/joysheet/measure-presentation.py) 和 [Word](../../../../scripts/joyword/measure-desktop-edit.py)。
