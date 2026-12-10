# JoyDeck Windows 内置适配器交付验证

从 65e096db 重建了 Windows x64 Debug 原生包。桌面和 CLI 的媒体、打印与视频适配器散列与打包报告一致。把两个主程序单独复制到仓库外的临时目录运行，完成 35 次 CLI 和 88 次 MCP 交互。Windows WPF 实际解码 H.264／AAC，静态 MP4 通过独立读取和解码。PDF 的幻灯片、备注、讲义及字体嵌入通过独立验证。

Windows 桌面打开带媒体的示例，验证插页、撤销重做、PPTX 保留另存和独立进程重开。三份原幻灯片 XML 保持原字节。

打包 CLI 的打印命令确实启动了内置打印适配器，临时目录内可核对适配器原字节和三页打印快照。自动化未取得可操作的交互对话框。用同一分页代码和 Windows 的 Microsoft Print to PDF 驱动直接写盘，独立解析确认输出为三页。

[打包与 Windows 验证记录](regression.json)
