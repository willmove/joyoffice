# JoyDeck 3D 材质与灯组回归

冻结版 `14cbb296`，前一候选 `017adf34`。渲染器按 DrawingML 元素层级和命名空间读取灯组、方向、旋转与材质，用独立材质参数构建光照。使用工作区已有的 XML 解析器，兼容旧原生项目中的无命名空间声明片段。旋转分支将显式 `rev` 作为画面平面内的灯组方向，已验证方向枚举的对应关系。现有光强参数、传统预设的默认映射和任意纬度经度旋转仍待继续校核。 [DrawingML 旋转定义](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.drawing.rotation) · [PowerPoint LightAngle 接口](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.threedformat.lightangle)

## PowerPoint 16 与图像回归

- 14 份兼容性文稿共 114 帧，与上一候选逐像素一致。新增严格命名空间、属性转义、同名扩展元素和旋转优先级的产品回归测试。
- PowerPoint 16.0.20625.20174 生成 15 页、90 个形状的实际文稿，覆盖默认材质与 14 种显式材质。PowerPoint 的 LightAngle 属性写出含 `rev` 的传统灯组。另用统一斜面样本对比了 8 页的四对等效角度。四对在 PowerPoint 及当前 JoyDeck 各自逐像素一致，上一候选仅一对一致。
- 9 条保留另存及重新生成路径的包内容与上一候选一致，冻结版回退保留 3D 的 PNG 和 GLB。5 份文件经 PowerPoint 回存后，当前版、上一候选和冻结版均可读回。当前版与上一候选的内容模型均一致。精确比对冻结版内容时，3D 样本存在旧模型差异，回退验收同时核对了包内的两项媒体。
- Windows 桌面打开 15 页原生样本，新增一页后做撤销、重做及保存重开，原有 15 个幻灯片部件逐字节保留。

## 工程检查

产品格式、严格 Clippy、来源指纹、依赖基线及 1,111 项产品测试通过。DeckCraft 来源账本仍有 97 个生产 Rust 文件记录，其中渲染器占 22 个。
