# CC Switch · AI Lab

Ubuntu amd64 安装包 4.0.53.4 新增 [GPT-6.3 Astra 原生持续模式自动适配](../scripts/ubuntu/README.md)。首次启用后，随 ChatGPT 的 deb 软件包升级自动检查。

## Windows 和 macOS 4.0.53.3

在 Windows 或 macOS 上把 CC Switch 放在固定位置。使用 Codex 0.177.4 和 AI Lab 直连供应商，API 地址填 `https://ai-lab.yanclex.com/api/v1`，格式选 Responses。只在供应商中填自己的业务 Key。

1. 选择已保存的 AI Lab 供应商，打开 **MCP → AI Lab**。
2. 选择保留当前搜索偏好、实时联网、仅缓存或关闭搜索，再点 **启用工具**。这是 Codex 全局搜索偏好。默认保留当前偏好。切换模式前请留意其他供应商也可能使用这个偏好。
3. 等当前工作结束后重启 Codex，新建会话。先问「搜索 IANA 的 Example Domains，给出来源链接」。检查原生搜索记录和链接，再试文生图。

本版本在供应商表声明 `supports_standalone_web_search`，在 Codex 的功能设置启用 `standalone_web_search`。网关必须提供 `POST /alpha/search`。新版客户端负责展示原生搜索过程。网关把网页查询交给 Responses 的 web_search 工具，每次单独计量。仅支持文本网页查询和基于 URL 的网页操作。图片搜索、PDF 截图以及临时结果编号等未支持的操作会明确报错。读取已有搜索时，用 `get_search_result` 和返回的原搜索编号。

生图工具通过 MCP 协议启动同一个 CC Switch 程序，无需 Python。若已启用独立的 `ai_lab_images`，保留它并跳过重复注册。新接入使用 `generate_image` 和 `get_image_result`，网关必须允许生图模型 gpt-6.2-astra。结果未知时只使用原编号读取。不要重新生成。生成文件在 Codex 配置目录的 `generated_images/cc-switch-ai-lab`。

在 **MCP → 添加** 中可以单独选择 Notion 或 Linear 的官方服务器，选择 Codex 并保存。按 Codex 提示以本人的工作区账号授权。它们走各自的连接，AI Lab Key 只用于网关。ChatGPT 账号专属功能仍需对应登录和授权。

停用时，在 AI Lab 对话框把搜索改为需要的偏好，在 MCP 列表关闭或移除 `ai_lab_tools`。如要彻底还原，请把 Codex 中上述两个搜索开关和 `web_search` 恢复为启用前的值。移动 CC Switch 后重新启用以更新路径。保留旧版程序可回退。
