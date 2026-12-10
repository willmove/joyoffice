# JoyWord 许可失败与跨版回退

冻结基线为 14cbb296。新增生产包安装验收用例，覆盖声明的许可文件缺失、包与索引的许可标识不一致、许可文件补齐后通过，以及自定义索引的既有兼容入口。

75 包在冻结版和当前发行路径间交叉重装，核对 569 个常规成员和 276 个许可文件。库存读回、8 个恢复点、4 个并发安装请求通过。四个待核验包再跑原地址下载安装、旧版重装和 Windows DOCX 重开。

Kamusi 项目负责人发布的 2008 年静态词表条款明确要求，将项目词条用作拼写检查器等衍生产品前取得书面许可。该条款解释了其后续发布范围，2005 年 Jambo 输入仍需当期授权文件。Longhorn 当前也有正式版权许可渠道。[Kamusi 项目负责人发布的词表](https://www.academia.edu/24292640/2008_English_Swahili_Kamusi_Project_Wordlist_for_Free_Non_Commercial_Use) · [Longhorn 权利许可](https://www.longhornpublishers.com/products-services/)

词库托管仍为 63／75。四包的新增原件和具体缺口已登记，托管切换等待与实际发行内容对应的授权和编辑输入。

[原件与授权追溯](../20261203-craft-source-recovery-word/README.md) · [安装回退验证](regression.json)
