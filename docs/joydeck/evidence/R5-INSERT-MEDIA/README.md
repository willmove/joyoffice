# JD-508 本地音视频插入

2026-12-29，Windows x64。基线为 `64960643`，代码为 `81438007` 和 `aa96398a`。本记录覆盖插入、重开和放映目标。切换声音、全部媒体编辑功能与其他平台验收另计。

## 使用方式与边界

在「插入」页选择「音频」或「视频」，通过原生文件对话框选择一个文件。文件读取、压缩媒体探测和解码首帧在后台执行。返回时核对文稿、版本和选区，防止把较早的结果插入别页。插入后选中对象。媒体、海报、点击动作和时序归入一次撤销。放映时点海报切换到相应媒体，同页仅一个活动播放目标。沿用 M 启停、J/K 定位和 V 静音。

- 音频接受 PCM WAV、MP3、M4A，视频接受 MP4。压缩音视频要求本机播放适配器能识别对应音视频流，视频还需要可解码首帧。文件上限为 32 MiB，去重后文稿媒体总量上限为 64 MiB，已知时长上限为一小时。保存还需满足整个文件的原有预算。
- WAV 检查 RIFF 长度、块边界与补齐、PCM 参数和完整采样。MP3 检查可选 ID3v2 标签后的帧头。MP4/M4A 检查有界容器、轨道类型和自包含数据引用。导入保留原始媒体字节，不将源文件路径放入文稿。受限子集不覆盖所有容器变体、编码器及损坏流。
- 音频海报复用画布扬声器图形，视频海报来自暂停时取得的视频帧。保留模式写入同一媒体部件的传统和 Office 扩展关系。向已有原生时序追加新媒体时保留原节点，分配新时钟 ID。复杂时序的其他修改仍执行原有拒绝策略。
- 新 CLI 入口要求新输出路径。省略 `--page N` 时使用第 1 页，输入也可为 `--new`。远端 JSON 命令不开放本地文件读取。剪辑、混音、循环和外链媒体的创作界面、WPS 播放与非 Windows 平台尚未在本切片验收。

## 复验

以下示例使用至少两页的 `base.pptx`，输出目录中应没有同名文件。

```powershell
$cli = 'target/debug/joydeck-cli.exe'
$media = 'tests/fixtures/joydeck/media'
& $cli import-audio base.pptx "$media/original-tone.wav" --page 1 --output audio.pptx
& $cli import-video audio.pptx "$media/original-h264-aac.mp4" --page 2 --output both.pptx
python docs/joydeck/evidence/R5-INSERT-MEDIA/verify.py both.pptx
cargo xtask check joydeck --validation
```

- [独立读包脚本](verify.py)对 PowerPoint 和 WPS 分别生成的四页文稿执行上述场景。两份输出的 WAV 均为 240,044 字节，MP4 均为 517,341 字节，与输入逐字节相同。扬声器海报为 192 × 192，视频海报为 640 × 360。两种关系指向同一内嵌部件，媒体时序与形状 ID 一致。[包和媒体指纹](verification.json)记录首次交叉验证使用的输出。
- 另向 PowerPoint 已含视频的原生第 2 页插入 WAV。逐个比对原媒体部件，全部未变。原有交互序列和视频节点解析后与原 XML 子树一致，新增音频序列与节点使用 ID 8 至 13。[时序记录](native-append.json)
- [媒体回归](../../../../crates/joydeck-shell/tests/insert_media.rs)检查撤销和重做、选区、重复嵌入复用、损坏海报、错误类型、截断、外部引用、超预算、原生与 PPTX 两种格式重开。Windows 适配器对重开 PPTX 中第二个媒体对象执行静音播放和定位，识别音轨及视频。另以无音轨 MP4 新建原生文稿，重开后添加 MP3 导出 PPTX，再添加 M4A 保存并重开成功。
- 最终代码 `aa96398a` 通过 `cargo xtask check joydeck --validation`，含来源指纹、依赖隔离、文档引用、格式、全目标严格 Clippy 和 1,233 项通过、0 项失败、1 项默认忽略的测试。忽略项为要求 NSIS 3.11 与指定运行库的安装器升级测试。CLI 对第 0 页、超出范围的页号、错用视频入口的 WAV 和已存在的输出路径均拒绝，原件不变。最终版本重新生成的两份交叉验证 PPTX 与首轮输出逐字节相同。
- 本分支记录自动检查与包级验证。JoyDeck 窗口、PowerPoint 和 WPS 的交互验证由集成会话单独记录。

## 公开格式依据

PCM 读取参考微软的 [RIFF 分块](https://learn.microsoft.com/en-us/windows/win32/xaudio2/resource-interchange-file-format--riff-)和 [WAVEFORMATEX](https://learn.microsoft.com/en-us/windows/win32/api/mmeapi/ns-mmeapi-waveformatex)。容器预检参考 [ISO BMFF 字节流说明](https://www.w3.org/TR/mse-byte-stream-format-isobmff/)及 ISO/IEC 14496-12 的本地数据引用。PPTX 复用 [MS-PPTX 嵌入媒体扩展](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-pptx/5e1b21c6-979f-45c5-8a46-fbef53a6e80a)，播放目标和时间节点参考 [PresentationML CommonMediaNode](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.presentation.commonmedianode?view=openxml-3.0.1)。
