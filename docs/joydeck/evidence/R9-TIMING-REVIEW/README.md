# JoyDeck 放映计时、PPTX 批注与旋转回归

2026-12-26 在 Windows 上对比同一台机器的 `35df4f3a` 与本次修订。覆盖 JD-701、JD-506、JD-602 的以下场景，未对整项作验收。

## T06 放映计时

使用 `joydeck-cli control` 新建四页，设置无切换效果、关闭单击换页、每页 2 秒自动前进。每组从第 1 页重新 `show.start`，用 `show.tick` 传入下列时长，读取 `page`、`slide_seconds` 和 `total_seconds`。

| 输入 | 修复前 | 修复后 |
| --- | --- | --- |
| 1 × 4.5 秒 | 第 2 页，0 秒 | 第 3 页，0.5 秒 |
| 6 × 0.75 秒 | 第 3 页，0 秒 | 第 3 页，0.5 秒 |
| 9 × 0.5 秒、90 × 0.05 秒 | 第 3 页，约 0.5 秒 | 第 3 页，约 0.5 秒 |
| 1 × 8.5 秒 | 第 2 页，未结束 | 第 4 页，已结束，累计 8 秒 |

每次推进只消费到下一个定时动作，余量交给下一步动画或下一页。切换后播放主序列，触发动画可以并行，最后一个效果完成后才开始停留计时。自动回归还覆盖 60 Hz 分片、暂停恢复、跳过隐藏页、循环、禁用计时及触发轨。零时长死循环或单次请求达到 4,096 个定时动作时暂停并返回错误。这里检查的是桌面和 CLI 共用的播放器状态，未进行投影仪、多屏或墙钟精度验收。

参考 [Microsoft 的切换计时说明](https://support.microsoft.com/en-us/powerpoint/set-the-timing-and-speed-of-a-transition)。

## T07 批注锚点与格式选择

新建矩形，添加“对象批注”和回复“复查”，导出后独立检查 ZIP 中的批注、作者、幻灯片和关系部件。旧版写出 `unknownAnchor`。首轮改成对象锚点后，PowerPoint 另存还会将同一文件内的传统扁平副本计为额外批注，一条线程变成三条。最终按整份文稿选择单一格式。有对象锚点、回复或已解决标记时仅生成现代批注，其余普通整页批注仅生成传统格式。现代批注在只支持传统批注的旧客户端可能不可见。

Windows 实机使用 PowerPoint 16.0.20625 与 WPS 12.1 分别打开、另存副本并重开。将两个产品生成的六个副本分别交给 JoyDeck CLI 打开、再次生成 PPTX，独立解析 XML 核对内容。

| 样本 | PowerPoint 与 WPS 另存后的 JoyDeck 读回结果 |
| --- | --- |
| 单页矩形 | 1 个线程和 1 个回复，幻灯片 256，矩形 260，文字均保留 |
| 复制整页 | 两页各 1 个线程和 1 个回复，分别绑定 256 → 260、257 → 277。删除第 1 页矩形后向原线程回复返回 `comment missing`，第 2 页可独立回复 |
| 传统整页批注 | 两个副本都只有 1 条，作者“校对”、正文“传统整页批注”均保留 |

自动回归覆盖顶层图形、表格、图表、文件与模型 ID 重排、命名空间别名、跨页错配、悬空锚点、复制页、移动及删除。移动原有矩形后，保留保存的现代批注部件字节不变。原 PPTX 的审阅部件发生变化或复制带批注的来源页时，保留保存会拒绝写出，仍可另存 `.joydeck`。显式重新生成可输出受支持的批注。文字范围、组内子对象及其他未建模的锚点仍需保留原包，不能承诺重新生成后保真。

格式依据为 [MS-PPTX CT_Comment](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-pptx/161bc2c9-98fc-46b7-852b-ba7ee77e2e54)、[CT_SlideMoniker](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-pptx/856b398e-1b99-46c7-aba1-d26043ba7968) 和 [MS-ODRAWXML CT_DrawingElementMonikerList](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/145d263b-da8a-4cad-b076-1e51a9d149bf)。

## T07 旋转保护

CLI 对 2 × 2 表格执行 30° 旋转，旧版接受并增加修订，新版在编辑前拒绝。命令及选区手势测试同时覆盖表格、图表及其与普通形状的混选。拒绝后所有对象、位置与修订保持不变。平移、整周旋转和普通形状旋转仍可执行。对原先已有的图形框属性，生成再读回的表格与图表均保留 35° 旋转和水平翻转，旧版会清零。这一项验证了 [PPTX 图形框变换属性](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.presentation.transform) 的数据往返，未验收第三方渲染角度。

## 复验命令

第一阶段对引擎、壳层、PPTX 和 CLI 运行联合回归，共 256 项通过，0 失败，0 忽略。

```sh
cargo test --locked -p joydeck-engine -p joydeck-shell -p joydeck-pptx -p joydeck-cli
cargo clippy --locked -p joydeck-engine -p joydeck-shell -p joydeck-pptx -p joydeck-cli --all-targets -- -D warnings
cargo fmt --check -p joydeck-engine -p joydeck-shell -p joydeck-pptx
python scripts/joydeck/check_sources.py
python scripts/check_docs.py
```
