# 更新日志

## 未发布

**更新内容**

* fix(window): 修复更新窗口开启 Mica 材质时材质几乎不透出、开关切换无可见变化的问题
* style(window): 对齐 Windows 11 材质分层，设置页卡片改为低透明度叠加并移除导航栏额外模糊，暗色下材质不再被卡片盖住
* style(preview): 预览窗口内容区交给窗口底，Mica 贯穿整窗（图片、PDF、PPTX 留白区同步透出材质），内容载体仍保留不透明表面
* fix(md): 移除 Markdown 查看器全局 body 底色，避免覆盖窗口透明底导致 Mica 材质被盖住
* style(preview): Markdown / PDF / PPTX 目录与备注侧栏改用统一 layer 半透明底并移除多余模糊与阴影，与设置页导航栏对齐

## v1.2.1 (2026-12-18)

**更新内容**

* perf(pptx): 相邻页预挂载与图片预加载，当前页独立合成层并隔离标题行/命令栏，改善翻页及界面动画卡顿
* fix(upgrade): 修复更新说明较长时下载进度区与内容重叠的问题
* style(header): 预览窗口标题行高度由 44px 调整为 32px，并同步更新设计文档与原型

## v1.2.0 (2026-12-18)

**更新内容**

* feat(pptx): 新增 PPTX 只读预览支持，覆盖 OOXML 解析、SVG + foreignObject 渲染、幻灯片导航、备注与缩放
* feat(pptx): 支持主题配色映射、Strict OOXML 与 UTF-16 XML、隐藏幻灯片、解析提示及占位符继承
* feat(pptx): 支持文本排版样式、竖排文本、项目符号、自动编号与 normAutofit 字号/行距缩放
* feat(pptx): 支持表格样式与条件区域、合并单元格、单元格边框/填充/竖排文本及局部覆盖
* feat(pptx): 支持图片裁剪、拉伸、平铺、色调与透明度效果，以及 EMF/WMF/TIFF 转 SVG/WebP
* feat(pptx): 支持 187 个 ECMA-376 预设几何、自定义几何公式与 arcTo，以及描边端点/连接和内阴影/柔化边缘/倒影效果
* feat(icon): 重新设计 Fluent 2 风格应用图标，更新 Windows 图标集与 favicon，移除 macOS/UWP 图标资源
* refactor(cache): PDF、EPUB、图片、视频与 PPTX 媒体缓存统一为 BLAKE3 内容寻址与原子写入
* fix(cache): 修复同大小同时间戳文件覆盖时 content_hash 返回旧摘要的问题
* fix(pptx): 修复 XML 部件在校验大小上限前按 512 MiB 上限完整解压的问题

## v1.1.0 (2026-12-16)

**更新内容**

* feat(window): 接入 Windows 11 Mica 窗口材质，设置页新增「窗口材质」开关，支持随应用主题切换亮/暗版
* feat: 升级前端基础依赖——Vue 3.6 RC、Vite 8（Rolldown）、Vitest 5、TypeScript 6（native bridge）、Pinia 4、Vue Router 5、Vue I18n 11
* feat: 代码检查与格式化切换为 Oxlint + Oxfmt，移除 Prettier 与旧 ESLint 配置
* feat(audio): LRC 歌词支持将单行内的多个时间标签展开为多条歌词
* fix(audio): 修正音频比特率获取逻辑，移除不必要的换算
* fix(preview): 修复 Excel 无工作表时的空数据异常，文件选择结果优先解析真实文件系统路径
* fix(preview): 迁移至 markdown-it-anchor，保留标题锚点跳转且不插入可见锚点符号
* fix(preview): 补充严格数组索引检查下的边界保护，覆盖音频、PDF、3D 模型与电子书预览
* chore(deps): 升级 Tauri 至 2.13.1 及相关插件至最新稳定版
* chore: 新增 mise.toml 并将工具链统一至 Node 26 / pnpm 12，CI 与文档同步更新
* chore: 清理未使用的 serde_json 依赖、失效的 @ts-expect-error 与 lint 告警

## v1.0.0 (2026-11-05)

**更新内容**

* feat: 预览界面全面重构——统一为「标题行 44px → 命令栏 40px → 内容区」三层外壳，移除页脚，元信息改由标题行胶囊承载，九种预览类型共用同一套按钮、抽屉与尺寸变量
* feat(preview): Markdown 新增目录抽屉、预览/源码切换、字号调节与复制全文，正文改为 760px 阅读列
* feat(preview): PDF 新增目录抽屉、适应宽度、缩放、旋转与页码跳转，页面改为纯画布渲染
* feat(preview): EPUB 改为命令栏 + 240px 目录 + 680px 阅读列，新增字号档位、三种阅读底色、底部进度条与「第 N 章 · 全书 x%」进度显示
* feat(preview): 字体预览新增字号阶梯、字形网格、自定义样例文本、明暗底切换与字体名复制；新增字体元数据解析及单元测试
* feat(preview): 3D 预览改为舞台卡片 + 命令栏，补线框、视角重置、自动旋转、背景切换与加载进度
* feat(preview): 代码预览新增语言标识、行号、自动换行、字号调节与复制；图片预览将缩放/旋转/适应窗口/全屏并入统一命令栏
* feat(preview): 压缩包预览新增就地过滤、按名称/大小/时间排序、展开/折叠与表头统计，改为统一的树形表格
* feat(preview): 不支持预览页改为居中状态卡片，展示格式与体积；卡片内不再重复放置标题行已有的打开入口
* feat: 音频预览重构为沉浸式单窗口界面，窗口恢复 DPI 换算并改为比例自适应
* fix(preview): 命令栏输入框改为定宽，避免输入文字后清空按钮撑宽导致工具栏抖动
* docs: 新增九种预览类型的 Fluent 界面原型与统一设计方案，以及音频预览设计稿与各类型规格同步
* chore(tooling): 接入 x18n 校验 i18n 键并迁移 i18n-ally 配置
* chore: 升级 Tauri 插件至 2.x 稳定版、iepub 至 1.3.7、tauri-plugin-updater 至 2.14.1，zip 依赖副本由 4 个收敛至 2 个
* fix: 升级 calamine 至 0.38.0，修复 Excel 解析拒绝服务漏洞

## v0.26.0

**更新内容**

* feat: 新增国际化支持，界面可选简体中文 / English，默认简体中文，语言设置持久化并在各窗口间同步
* feat: 托盘菜单、系统对话框与窗口标题随语言切换，托盘菜单在语言变更后即时重建
* feat: 视频播放器控件语言、Element Plus 组件语言跟随应用语言
* feat: 图片预览新增旋转（左右各 90°）、适应窗口、实际大小 1:1 与全屏
* feat: 图片默认改为适应窗口显示，修复大图打开后只显示左上角的问题
* feat: 图片预览支持双击在适应窗口与实际大小之间切换
* feat: 音频预览新增 wav / flac / opus，均由 WebView2 原生解码，无需后端转码
* fix: 设置页「支持的格式」补齐音频分类（此前遗漏，仅展示 9 类）
* fix: 文件大小缺失时页脚显示「NaN TB」，改为回退为占位符（「暂不支持」页与预览数据就绪前会触发）
* feat: 随包分发精简版 ffmpeg/ffprobe，不再依赖系统安装或 PATH 中的 ffmpeg
* feat: 视频转码改用 Media Foundation（h264_mf）编码，移除 libx264，规避 GPL 分发义务
* perf: ffmpeg 按白名单裁剪，217 MB → 10.7 MB；ffprobe 改为独立极简构建，18 MB → 4.3 MB
* fix: ffprobe 补入 aac 解码器，修复 ts/m2ts 内 AAC 的采样率与声道数探测为 0
* ci: 打包前自动构建随包 ffmpeg，补齐 arm64 交叉编译，并新增 fmt/clippy/test 门禁
* refactor: 抽取 quicklook-cache 统一缓存逻辑，PDF 文档缓存改为 LRU 多文档
* refactor: 统一错误类型为 QuickLookError 并保留错误链
* chore: 移除 capi C FFI 导出、未使用的 IPC 命令与死代码
* chore: 升级 Tauri 相关依赖
* test: 补充纯函数单元测试，内联用例迁移到独立测试文件

## v0.26.0-beta.1 (2026-11-02)

**更新内容**

* feat: 随包分发精简版 ffmpeg/ffprobe，不再依赖系统安装或 PATH 中的 ffmpeg
* feat: 视频转码改用 Media Foundation（h264_mf）编码，移除 libx264，规避 GPL 分发义务
* perf: ffmpeg 按白名单裁剪，217 MB → 10.7 MB；ffprobe 改为独立极简构建，18 MB → 4.3 MB
* fix: ffprobe 补入 aac 解码器，修复 ts/m2ts 内 AAC 的采样率与声道数探测为 0
* ci: 打包前自动构建随包 ffmpeg，补齐 arm64 交叉编译，并新增 fmt/clippy/test 门禁
* refactor: 抽取 quicklook-cache 统一缓存逻辑，PDF 文档缓存改为 LRU 多文档
* refactor: 统一错误类型为 QuickLookError 并保留错误链
* chore: 移除 capi C FFI 导出、未使用的 IPC 命令与死代码
* chore: 升级 Tauri 相关依赖
* test: 补充纯函数单元测试，内联用例迁移到独立测试文件

## v0.25.0 (2026-10-17)

**更新内容**

* refactor: 移除 vcpkg 相关配置，HEIC/HEIF 解码改用纯 Rust 的 heic-rs
* perf: 视频转码优先使用独显/核显硬件编码，失败回退 libx264
* perf: 音频已是 AAC 时直接复制，避免二次转码
* perf: epub 链接解析缓存 spine 表，资源内联改为单遍缓冲并降级日志
* fix: 转码子进程不再弹出终端窗口，HLS 缓存 key 纳入 size/mtime
* fix: 统一压缩包目录树构建，修复缺中间目录时条目丢失
* fix: 压缩包密码输错后支持重新输入
* fix: 修复 Book 章节越界/属性误匹配/根路径链接，缓存 Arc 化并限量淘汰
* style: Book 阅读字体对齐 Element Plus 字系
* chore: 升级依赖（tauri 2.12.4 等）

## v0.24.1 (2026-10-16)

**更新内容**

* fix: 打包时内置 Visual C++ 运行时（bundleVCRuntime），修复全新系统缺少 MSVCP140.dll 无法启动的问题
* chore: 更新版本号至 0.24.1

## v0.24.0 (2026-09-28)

**更新内容**

* chore: 升级 Tauri 至 2.12，Rust crate 迁移至 edition 2024
* perf: 移除 Naive UI，全面改用 Element Plus 并按需引入以减小打包体积
* chore: 升级 archive 相关依赖（zip 8.6.0，xz 解压迁移至 lzma-rust2，ruzstd 0.9，hadris-cpio 2.4）
* chore: 统一 cpio/zst 日期格式为 YYYY-MM-DD HH:MM:SS
* chore: audio 的 lofty 升至 0.25.4
* chore: 优化 Sentry 初始化，调整采样率并移除 replay 集成
* chore: 移除未使用的依赖与冗余代码，简化音频组件
* docs: 添加隐私政策文档，更新架构文档

## v0.23.2 (2026-08-13)

**更新内容**

* chore: 更新版本号至 0.23.2
* chore: 优化脚本源安全策略

## v0.23.1 (2026-08-12)

**更新内容**

* fix: 优化语言识别逻辑并增强错误处理
* feat: winget 发布流程支持动态获取最新发布标签
* fix: 修正发布工作流名称与触发条件

## v0.23.0 (2026-08-06)

**更新内容**

* feat: 恢复 HEIC/HEIF 图片预览支持，更新 vcpkg/libheif 构建配置 (#70)
* feat: 预览窗口创建时设置大小并居中显示
* feat: 预览窗口路由跳转改用原生 navigate，替代 eval 注入 JS
* feat: 移除 CSP 中的 `unsafe-eval`，增强安全性
* feat: 键盘钩子增加防重入机制，并优化内存序以提升并发安全
* feat: 预览窗口生命周期增加 RAII 保护
* feat: 多个 IPC 命令改为异步执行，引入 memmap2 优化大文件处理
* feat: ffmpeg 检测结果改为 store 缓存，启动时重置并增强错误处理
* feat: 改进 pdfium 库加载逻辑，增强错误处理与日志
* feat: 增强音频元数据、Markdown 加载、默认程序名获取等错误处理
* feat: 增强 ShellView / ShellItems 查询的容错逻辑
* feat: AR 归档条目改用头部存储的 mtime 显示修改时间
* feat: quicklook-archive 支持按需启用 C ABI 导出（`capi` feature）
* feat: 日志改为 1MB 轮换并保留最近 6 个文件；修复日志级别设置不生效
* feat: 组件卸载时补充清理逻辑，避免内存泄漏
* fix: 调整日志文件大小限制和轮换策略

## v0.22.2 (2026-07-20)

**更新内容**

* feat: 添加支持预览加密的压缩文件
* 将 pdf 归属到 Doc 类型，并重构 pdf 阅读器
* feat: Book 类型增加 epub 格式支持
* 优化 PDF 渲染
* chore: 升级依赖版本

## v0.22.1 (2026-07-17)

**更新内容**

* refactor: 移除 mobi 电子书预览支持，Book 类型仅保留 epub

## v0.22.0 (2026-07-01)

**更新内容**

* feat: 新增 epub/mobi 电子书预览支持
* refactor: book.vue 重构，从 PDF 预览切换为电子书章节 HTML 渲染
* feat: 新增 quicklook-book crate，支持 epub/mobi 格式解析

## v0.21.0 (2026-06-12)

**更新内容**

* refactor: 统一错误处理并拆分 command/preview 模块
* feat: 添加 jxl 格式支持
* feat: 增加 rar rb dart 格式支持
* 添加 Model 类型支持（gltf、glb、stl、obj）

## v0.20.0 (2026-06-02)

**更新内容**

* feat: 优化更新页面样式
* feat: 优化设置页面
* feat: 主流压缩格式预览支持
* refactor: 优化全局的样式

## v0.19.0 (2026-06-02)

**更新内容**

* feat: 允许用户为 Code 和 Video 类型自定义支持的文件扩展名
* refactor: 按照 rust 推荐的风格优化代码
* 增加支持的图片类型的格式（tiff'、tif、tga、pbm、pgm、ppm、qoi、exr、heic和heif）

## v0.18.1 (2026-05-11)

**更新内容**

* 重构 ffmpeg 相关代码
* 修复 ffmpeg 转码的时候窗口有可能出现无响应的问题
* 更新链接由 Github 优先改为 Gitee 优先

## v0.18.0 (2026-05-08)

**更新内容**

* chore(deps): 升级依赖
* 增加选项支持使用本机 ffmpeg 来播放非 h264 编码的 mp4 格式的视频
* feat: 在设置页面增加清理 ffmpeg 转码的缓存文件功能

## v0.17.1 (2026-03-25)

**更新内容**

* chore: 升级 tauri 相关依赖
* 修复预览 pdf 时拖动滚动条页面渲染错位问题

## v0.17.0 (2025-10-27)

**更新内容**

* fix: 修复在预览图片时拖拽会超出容器的问题
* feat: 禁用webview 默认的右键菜单；增加 Esc 关闭窗口功能
* deps: 升级依赖

## v0.16.1 (2025-10-10)

**更新内容**

* 升级依赖和移除未使用的依赖

## v0.16.0 (2025-09-22)

**更新内容**

* 增加 rustfmt 配置
* 将 Txt 类型的预览合并到 Code 类型中
* 重构音频预览
* 增加暗黑模式

## v0.15.1 (2025-09-13)

**更新内容**

## 变更内容

* fix: 修复 handsontable 升级后的 xlsx 格式预览样式问题
* feat: 将 docs 相关的功能拆分为单独的 crate

## v0.15.0 (2025-09-11)

**更新内容**

## 版本更新

* feat: pdfjs 相关的 cmaps 文件由手动复制到 public 目录改为自动
* feat: 设置中添加日志等级的设置；日志现在默认关闭
* feat: 预览的图片格式增加 psd
* refactor: rust 中移除未使用的 crate

## v0.14.0 (2025-08-22)

**更新内容**

* build: 升级依赖
* feat: 将 archive 相关的逻辑拆分为单独的 lib

## v0.13.1 (2025-07-19)

**更新内容**

* feat: Code 类型的文件中增加 .log 格式的文件支持
* fix: 修复在预览时无法使用默认应用程序打开当前文件

## v0.13.0 (2025-07-03)

**更新内容**

* 更新支持的压缩文件格式，添加对 tar、gz、bz2、xz 和 7z 的支持，并优化相关功能

## v0.12.0 (2025-07-02)

**更新内容**

* feat: 优化升级流程和界面
* fix: 修复预览图片时不能自动居中的问题
* feat: 增加关闭和启用自启的功能
* chore: 同步 ci 的 pnpm 和 nodejs 版本号
* chore: 升级 tauri 依赖到最新版本
* chore: 升级 leafer-ui 相关依赖到 1.8.0
* chore: 升级 elementPlus 和 vueuse
* feat: Code 类型中添加对新文件类型的支持，包括 styl、pug、lua、r、d、vb、pas、scala 和 m

## v0.11.1 (2025-07-01)

**更新内容**

* feat: 优化升级流程和界面 by @GuoJikun
* fix: 修复预览图片时不能自动居中的问题

## v0.11.0 (2025-07-01)

**更新内容**

feat:

* 开发环境禁用 Sentry

重构：

* 优化全局静态变量的声明
* 对预览子窗口进行命名
* 重构 PDF 预览页面
* 移除 rust 依赖 docx-rs 相关的代码

Chore：

* 升级 tauri 相关的依赖到最新版本

## v0.10.0 (2025-03-29)

**更新内容**

升级依赖：

* `@handsontable/vue3` 升级到 `15.2.0` 版本
* `@sentry/vue` 升级到 `9.10.1` 版本
* `@shikijs/markdown-it` 升级到 `3.2.1` 版本
* `@vicons/fluent` 升级到 `0.13.0` 版本
* `@vueuse/core` 升级到 `13.0.0` 版本
* `handsontable` 升级到 `15.2.0` 版本
* `leafer-ui` 升级到 `1.5.1` 版本
* `naive-ui` 升级到 `2.41.0` 版本
* `pdfjs-dist` 升级到 `5.0.375` 版本
* `pinia` 升级到 `3.0.1` 版本
* `shiki` 升级到 `3.2.1` 版本
* `xgplayer` 升级到 `3.0.21` 版本
* `xgplayer-music` 升级到 `3.0.21` 版本

优化：

* 美化升级页面的显示效果

## v0.9.0 (2025-03-27)

**更新内容**

* 升级sentry和docxPreview 依赖
* 修复选择文件弹窗中在修改文件名时出现的非预期现象
* 升级 windows crate 到 0.60 版本

## v0.8.6 (2025-03-06)

**更新内容**

修复：

* 修复标题部分无法拖动、顶部的操作按钮当空间不足时会变形缩小
* 修复权限缺失

## v0.8.5 (2025-02-12)

**更新内容**

修复：

* 修复 shiki 中的 wasm 加载失败问题

## v0.8.4 (2025-02-12)

**更新内容**

功能：

* vue 端增加 sentry 监控
* 增加 gitee 升级渠道

## v0.8.3 (2025-02-11)

**更新内容**

Fixed：

* 修复处于资源管理和桌面时重命名文件时错误的触发预览
* 修复 ts 类型错误

## v0.8.2 (2025-01-08)

**更新内容**

Bug 修复：

* 修复文件选择弹窗中处于桌面库无法预览问题
* 修复在 win10 桌面无法预览问题

## v0.8.1 (2025-01-07)

**更新内容**

Bug 修复：

* 修复程序启动后第一预览发生在桌面时导致的程序异常终止问题
* 修复在弹窗中预览文件时无法预览库下面的文件

CI：

* 增加 PR 和直接推送到主分支时增加 TS 类型检测

## v0.8.0 (2025-01-06)

**更新内容**

新增：

* 添加预览选择文件弹窗中的文件

## v0.7.2 (2024-12-30)

**更新内容**

修复预览时程序崩溃问题

## v0.7.1 (2024-12-30)

**更新内容**

更换密钥

## v0.7.0 (2024-12-30)

**更新内容**

新增功能：

* 增加 `docx` 格式的解析
* 预览界面使用默认程序打开改为具体的程序

优化：

* 窗口大小设置为屏幕的 80%
* 设置界面显示支持预览的格式
* 键盘钩子的监听改为异步
* 程序默认在打开的时候不创建新窗口

## v0.6.0 (2024-12-13)

**更新内容**

新增：

* 增加 `sql` 文件的预览
* 为 vue 增加全局的错误日志
* 增加更新界面

优化/修复：

* 优化 `md` 文件的预览样式
* 修复 win10 无法在桌面预览问题
* 在代码语法高亮时，将 cjs、mjs、js 统一为 js；将 cts、mts、ts 统一为 ts; 将 markdown、md  统一为 md
* 修复 PDF 因字体加载失败而显示异常

CI：

* 打包方式更改为 `nsis`
* 增加 windows aarch64 打包

## v0.5.0 (2024-11-28)

**更新内容**

新增：

* 增加日志持久化功能
* 更换图标
* 添加 excel 解析

修复：

* 修复预览代码文件一直处于 loading 状态

## v0.4.0 (2024-11-26)

**更新内容**

功能：

* 在预览窗口顶部增加文件名称显示
* 增加压缩文件 Zip 格式的预览

## v0.3.0 (2024-11-22)

**更新内容**

新增：

* 在预览文件时增加使用系统默认程序打开该文件的功能
* 在预览界面增加通过推荐程序列表打开文件功能
* 添加 pdf 格式的预览

修复：

* 窗口全部关闭不再退出应用，只有当真正点击退出时才退出

优化：

* 优化设置窗口的打开
* 修复预览 markdown 文件时页脚没有显示文件信息的问题
* 修复当资源管理器是前置窗口且没有选中文件时按空格导致程序异常退出问题
* 移除暂不支持的类型
* 优化文件扩展的判断逻辑
* 将文件大小的获取由 web 端转移到 rust 端

## v0.2.0 (2024-11-20)

**更新内容**

_No release notes_

## v0.1.0 版本 (2024-11-13)

**更新内容**

功能:

* 增加视频文件的预览
* 增加 markdown 格式的预览
* 增加文本文件的预览
* 增加代码源码的预览
* 增加字体样式的预览
