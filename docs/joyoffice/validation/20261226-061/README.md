# JoyOffice 0.6.1 跨产品验证

基线为 2026-12-26 的 `main`、提交 `35df4f3a`。本次使用 Windows x64、Rust 1.100.1 和本机 Microsoft Office 16.0 Build 20625、WPS Office 12.1.0.30323。原生互操作通过桌面程序的 COM 接口执行。独立解析 ZIP/XML 和 PDF 的结果与程序内断言分开记录。没有将自动操作计为人工验收。

## 第一阶段

| 任务 | 复现与修复 | 验证和边界 |
| --- | --- | --- |
| T01 修订 | 原先插入脚注、尾注、超链接、公式、域、题注或表格后，拒绝修订仍有新增内容。现在保留对象的修订和选中原文的删除修订。 | [普通与强制修订用例](../../../joyword/r8/REVIEW-061.md)。下文列出外部程序重新保存和拒绝的结果。 |
| T02 折旧 | 第 5 期由错误的 42 改为 0。 | [折旧率、残值、跨年与日期系统](../../../joysheet/validation/20261226-financial.md) |
| T03 利息 | 2023-01-01 发行、7 月 1 日首付息、10 月 1 日结算，半年付息、基准 0、FALSE 的结果由 25 改为 75。 | T02、T03 共 12,412 个 Excel 结果一致。WPS 主矩阵仍有 490/2,226 项口径差异。 |
| T04 目录 | 有未决修订时目录和链接目标不再拼接新旧标题，跳过已删除标题及域并重排编号。 | [含 DOCX 重开、段落合并和 TC 域](../../../joyword/r8/REVIEW-061.md) |
| T05 属性 | XLSX 无损写出保留创建时间、修改时间和最后修改人。生成程序由 GridCraft 改为 JoySheet。 | 56 个既有 XLSX，独立比对下文各字段。 |
| T06 放映 | 四页各 2 秒，旧版单次前进 4.5 秒会停在第 2 页起点。现与 9 次半秒推进一致，在第 3 页停留 0.5 秒。 | [定时、隐藏页、暂停、循环和动作预算](../../../joydeck/evidence/R9-TIMING-REVIEW/README.md) |
| T07 演示文稿 | 现代批注写出对象锚点，避免两种格式同时写出导致 PowerPoint 显示三条。禁止新建无法保真的表格和图表旋转，保留已导入的旋转及翻转。 | [六个原生另存样本与保留写回边界](../../../joydeck/evidence/R9-TIMING-REVIEW/README.md)。不支持现代批注的旧客户程序可能不显示线程。 |

### XLSX 保存和文档属性

[独立脚本](../../../../scripts/check_office_exchange.py) 对 `scripts/joysheet/tests/data` 下 56 个文件运行 `file.saveBytes`，分别从输入和输出读取 `docProps/core.xml`、`docProps/app.xml`。比较字段值并检查输出的时间类型，不将修改人信息写入报告。

| 核对项 | 0.6.0 | 修复后 |
| --- | ---: | ---: |
| 保留创建时间 | 0/27 | 27/27 |
| 保留上次修改时间 | 0/39 | 39/39 |
| 保留最后修改人 | 0/39 | 39/39 |
| 保留作者 | 18/18 | 18/18 |
| 应用名为 JoySheet | 0/56 | 56/56 |

保留原日期精度和时区，时间采用 `dcterms` 及 `xsi:type="dcterms:W3CDTF"`。已编辑工作簿主动保存或另存时以首选项的用户名和当前 UTC 时间更新最后修改信息，首次保存本地新工作簿才生成创建时间。只在成功写入、校验目标后提交到会话。覆盖保存失败、重试、撤销再保存、未修改文档重复保存、旧 JSON 默认值、XML 转义。CLI 的 `check` 将属性差异计入既有 `package` 类别，维持 JSON 结构。

实窗生成带中文和空格路径的工作簿，Excel 与 WPS 各自打开，核验中文和 emoji，修改 K3、另存、重新打开。两份副本回到 JoySheet 后均能读取外部修改，C6 为 14，再导出仍保留原有的两个时间字段和修改人。

## 第二阶段

- [地区格式](../../../joysheet/validation/20261226-regional-formats.md) 覆盖中文简繁、英语、日语、韩语的显式地区标记、星期、月份、时间、币种与数字。Excel 1900、1904 日期系统分别验证 336 行并重开。WPS 仍有 129 行显示口径不同，需区分初始缓存和原生重算。
- [演示文稿剪贴板](../../../joydeck/evidence/R9-CLIPBOARD-CANVAS/README.md) 覆盖跨文稿富文字、媒体资源和内部目标的作用域。
- Windows 桌面回归用 `scripts/joysheet/smoke-native.py` 和 `scripts/verify_save_changes.py sheet`。在销售样例旁新建工作簿，B1:C1 复制到 B6:C6，初值 40，改 B6 后 C6 为 14。保存重开保留相对引用。另测取消、临时文件被占用、重试、仅关闭目标窗口及放弃修改。使用生产 GPUI 窗口和合成输入，未执行 macOS 的 C6 场景。

### DOCX 双向交换

[复验脚本](../../../../scripts/check_office_exchange.py) 从“甲方同意原条款。”生成 7 份 DOCX，均开启修订，公式、域和表格替换“原条款”。另对源文件在 Word、WPS 中分别另存、关闭、重开、全部拒绝。原生程序共 14 次都恢复原始正文和单段结构，修订、脚注、尾注、链接、表格、公式及域计数都为零。

这轮外部对照补了四项内部读回发现不了的问题。

| 实测差异 | 修正与复验 |
| --- | --- |
| Word 拒绝插入的表格时删除了前四个字 | 对照 Word 自身生成的表格，在行插入标记外补齐单元格的结束标记。两个原生程序均保留八个原字符。 |
| 原生程序拒绝链接后留空域，WPS 重存时不再识别文字修订 | 将完整超链接域置于同一修订内。两边拒绝后链接与域均为零。JoyWord 另测接受后保留目标。 |
| WPS 拒绝末尾题注后留下第二段 | 写出题注前插入的段落标记。Word 和 WPS 均还原为一段。 |
| 原生程序把公式修订移到公式或公式运行内部，JoyWord 拒绝后仍有数学节点 | 只提升完整、作者和时间一致的插入。部分、混合作者和未知结构保留原始 XML。两份副本接受后都保留 x+2，拒绝后都无数学节点。 |

将两款软件另存的 14 份文件交回 JoyWord，分别执行拒绝、保存、解包。逐个检查正文、段落和残留节点，14 份全部符合预期。完整公式接受与拒绝的边界见[专项记录](../../../joyword/r8/REVIEW-061.md)。

### 中文网格和分页

19 份 DOCX 交给 Word 和 WPS 各导出一套 PDF，按字形起点核对。48 组中文首行字数从 22 组吻合提高到 48 组，最大字距误差约 0.033 磅。A4 公文边界为每行 28 字、每页 22 行，1,232 字占两页，1,233 字进入第三页。首字基线由 131.55 磅改为 128.02 磅，两款参考软件分别为 128.06、128.09 磅。中西文混排仍有最高 0.79 磅差异。详见[数据和限制](../../../joyword/r8/REVIEW-061.md)。

### Windows 双窗口剪贴板

- JoyWord 使用两个独立进程，在源文档全选复制“甲方同意原条款。”，在目标文档“乙方复核。”末尾粘贴、撤销、重做。桌面正文和会话读取一致，目标版本依次为 1、2、3、4，源文稿保持原文。
- JoyDeck 使用[两份具有相同页 ID 的文稿](../../../joydeck/evidence/R3-CLIPBOARD-LINKS/README.md)的独立副本。从源页对象 2 按 Enter 进入原位编辑，通过 Ctrl+C 复制两段选中文字，在另一个进程的空白画布上 Ctrl+V。对象由 2 个增至 3 个。保存 PPTX 后用 CLI 和独立 XML 解析复核，第一段保留粗体并去掉内部跳转及悬停链接，第二段保留 `https://example.org/clipboard`。未测试全部源程序的富文本交换。
- 以上两组用实际桌面窗口和系统剪贴板。窗口选择与输入通过自动化完成，保存文件检查与窗口读数交叉验证。没有覆盖 macOS、Linux 或真机双屏放映。

## 回归入口与样本

在仓库根目录使用以下命令。Windows 可用 Python 3 的 `python` 启动器。临时目录应选未占用路径，文件均为人工构造的测试夹具或仓库既有样本。

```text
cargo fmt --all -- --check
cargo build --locked -p joyword -p joysheet -p joydeck -p joyword-cli -p joysheet-cli -p joydeck-cli --features joysheet/automation,joydeck/validation
cargo clippy --workspace --lib --bins --locked -- -D warnings
cargo test --workspace --locked --no-fail-fast
python scripts/check_docs.py
python scripts/check_gates.py
python scripts/joydeck/check_sources.py
python scripts/joydeck/check_dependencies.py
python scripts/joydeck/check_refactor_docs.py
python -m unittest discover -s scripts/tests
python scripts/check_office_exchange.py --word-cases target/review-cases
```

外部另存时保留修订，在同一目录下按文件名附加 `.ms` 和 `.wps`，例如 `equation.ms.docx`。执行 `python scripts/check_office_exchange.py --native-cases target/review-cases` 即可用 JoyWord 回读 14 份副本。脚本本身不安装或调用 Office。

- 18 个 DOCX 样本可打开。53 个 PPTX 中 52 份有效，共 172 页，逐份与包内页数匹配。损坏样本 `broken.pptx` 按预期拒绝。
- 56 份 XLSX 按样本的中文或英文地区设置检查，31,370 个公式全部有缓存，往返无类别差异。默认严格阈值下有 125 个数值不完全匹配，其中现金流 110 项、多元回归 15 项，均符合仓库对应专项的既有误差门槛。保留这一差异，不把 CLI 的原始数值报告记成全匹配。
- 本轮合成的 Excel 工作簿还独立复核 12,412 个财务公式和 672 个地区格式结果，严格比较没有失配。WPS 的差异和适用范围见上文。

### 测试环境与结果

- 运行代码基线为 `8823d395`，套件版本 0.6.1。锁文件只调整 67 个工作区包的版本。三产品 `release-version` 按各自标签解析为 0.6.1。当时下载页保留 0.6.0 的已发行链接，正式发布后由 #176 更新到 0.6.1。
- 全工作区 Rust 测试和文档测试合计 **6,986 通过，0 失败，4 忽略**。工作区格式、库和可执行程序的严格 Clippy 已通过。Sheet 和 Deck 的修改包还运行了全目标 Clippy。Word 采用产品工程的库与可执行程序口径，额外尝试的全目标检查在既有测试的 unwrap 和 panic 等位置报错，没有调整检查规则。
- Python 回归共 231 项，217 项通过，14 项因环境或平台跳过。运行测试进程时仅对本地临时 Git 仓库隔离了宿主的 `GIT_CONFIG_COUNT` 注入。Windows 上 `test_linux_desktop` 恢复环境变量后会丢失值为空的 Git 配置项，继而导致后续临时仓库初始化失败。未修改系统或项目 Git 配置。
- JoyWord `verify-r8.py` 和 144 DPI 的固定字体 PNG/PDF 基准通过。用集成版 CLI 直接导出 PDF，再次复核 48 组首行和两份 A4 文件的逐页字数。
- 四项 Rust 默认忽略用例涉及 NSIS 与运行库、Release 性能计时、大图恢复体积测量、本地授权楷体。未进行跨平台安装、真机多屏、实际打印或签名发行验收。

### PDF 内部链接性能测试的 CI 波动

2026-12-27，`main` 的 [macOS 检查](https://github.com/willmove/joyoffice/actions/runs/52058549053/job/160965956627)中，内部链接测试测得四倍数据量耗时约 10.0 倍，超过原有 9 倍门槛。同一代码在集成 PR、下载链接 PR 和上一次 `main` 检查的 macOS 作业均通过。该测试的单轮耗时不到一秒，原先集中测试大样本后集中测试小样本，同时运行的其他测试可能影响两组计时。现有证据不能单独确定此次波动的具体来源。

测试现先预热两组数据，交替测量七对样本，使用倍率中位数并保留原有的 9 倍门槛。Windows x64 使用 CI 的优化配置运行全部 71 项 PDF 单元测试，随后将完整套件以双线程重复五次，355 项均通过。性能测试单独重复 20 次也全部通过，中位倍率约 3.49–4.11。临时让每条链接重新扫描全部书签后，倍率中位数为 12.82，测试按预期失败。反例结束后恢复索引实现。该调整只影响测试，不改变已发布的 0.6.1 软件包。

## 缺口清单复核

- [JD-305](../../../joydeck/evidence/R3-HOME-EDITING/README.md) 取 #171 的实际范围。[设计页](../../../../crates/joydeck-ui-gpui/src/chrome.rs) 和[切换页](../../../../crates/joydeck-ui-gpui/src/ribbon_reference.rs) 分别接入主题、变体和换片操作。用 `joydeck-cli control` 新建两页，应用“现代商务”、变体 1、左推进 800 毫秒、允许单击及 3 秒换片、全部应用、撤销和重做，修订依次为 2 至 7。另有四页定时放映测试。以上证明对应功能有可执行入口，旧版同名查询协议及所有实窗场景仍需核对。
- [命令矩阵](../../../joydeck/COMMANDS.csv) 有 329 条，更新 9 条，239 条 UI 仍待分类。JD-505 和 JD-603 依据已有排序、节和几何代码转入进行中。Krilla 仅有一个 registry 来源，JD-604 的输出验收仍开放。
- [M7.4](../../../joysheet/CONTROL.md) 采用 [GitHub Releases 更新器](../../RELEASE-PLATFORMS.md)，旧“更新源未配置”描述已更正。
