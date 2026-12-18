# 使用到的开源软件

## Rust 依赖

**Tauri（框架 + 插件）**

- [tauri](https://github.com/tauri-apps/tauri) — 跨平台应用开发框架与官方插件（opener / fs / dialog / shell / store / log / autostart / single-instance / updater）

**Windows 平台集成**

- [windows](https://github.com/microsoft/windows-rs) — Windows API 绑定

**序列化与基础库**

- [serde](https://github.com/serde-rs/serde) — 序列化/反序列化
- [serde_json](https://github.com/serde-rs/json) — JSON 支持
- [log](https://github.com/rust-lang/log) — 日志门面
- [regex](https://github.com/rust-lang/regex) — 正则表达式
- [urlencoding](https://github.com/bt/rust_urlencoding) — URL 编码
- [chrono](https://github.com/chronotope/chrono) — 时间日期处理
- [blake3](https://github.com/BLAKE3-team/BLAKE3) — BLAKE3 内容摘要（内容寻址缓存）

**压缩与归档（crates/archive / crates/docs）**

- [zip](https://github.com/zip-rs/zip) — ZIP 格式（归档与 PPTX/Office 容器）
- [tar](https://github.com/alexcrichton/tar-rs) — TAR 归档
- [flate2](https://github.com/rust-lang/flate2-rs) — gzip / zlib 压缩
- [bzip2](https://github.com/alexcrichton/bzip2-rs) — bzip2 压缩
- [lzma-rust2](https://github.com/hasenbanck/lzma-rust2) — xz / lzma 压缩（纯 Rust，移植自 xz for Java）
- [sevenz-rust](https://github.com/dyz1990/sevenz-rust) — 7z 格式
- [ruzstd](https://github.com/KillingSpark/zstd-rs) — Zstandard 压缩 (tar.zst)
- [hadris-cpio](https://github.com/hxyulin/hadris) — CPIO 归档
- [ar](https://github.com/mdsteele/rust-ar) — Unix ar 归档（.a / .deb 外层）

**图像处理**

- [image](https://github.com/image-rs/image) — 通用图像编解码
- [psd](https://github.com/soenkehahn/psd) — PSD 解析
- [heic-rs](https://github.com/tbraun96/heic-rs) — HEIC/HEIF 纯 Rust 解码（MIT OR Apache-2.0）
- [jxl-oxide](https://github.com/tirr-c/jxl-oxide) — JPEG XL 解析

**文档解析（crates/docs）**

- [calamine](https://github.com/tafia/calamine) — Excel 文件解析
- [csv](https://github.com/BurntSushi/rust-csv) — CSV 文件解析
- [roxmltree](https://github.com/RazrFalcon/roxmltree) — OOXML XML 只读解析（PPTX）
- [emf-core](https://github.com/mythrnr/emf-rs) — EMF 解析与 SVG 转换（PPTX 矢量图）

**电子书解析（crates/book）**

- [epub](https://crates.io/crates/epub) — EPUB 电子书解析（章节/目录/HTML 提取）

**音频元数据**

- [lofty](https://github.com/Serial-ATA/lofty-rs) — 音频元数据读取

## JavaScript / TypeScript 依赖

**框架与 UI**

- [vue](https://github.com/vuejs/core) — 前端框架
- [vue-router](https://github.com/vuejs/router) — 路由
- [pinia](https://github.com/vuejs/pinia) — 状态管理
- [element-plus](https://github.com/element-plus/element-plus) — UI 组件库
- [@element-plus/icons-vue](https://github.com/element-plus/icons) — Element Plus 图标
- [@vueuse/core](https://github.com/vueuse/vueuse) — Vue 组合式工具集
- [@vicons/fluent](https://github.com/07akioni/vicons) — Fluent 风格图标

**Markdown 渲染**

- [markdown-it](https://github.com/markdown-it/markdown-it) — Markdown 解析器
- [markdown-it-abbr](https://github.com/markdown-it/markdown-it-abbr) — 缩写支持
- [markdown-it-anchor](https://github.com/valeriangalliat/markdown-it-anchor) — 标题锚点
- [markdown-it-container](https://github.com/markdown-it/markdown-it-container) — 自定义容器
- [markdown-it-deflist](https://github.com/markdown-it/markdown-it-deflist) — 定义列表
- [markdown-it-emoji](https://github.com/markdown-it/markdown-it-emoji) — Emoji
- [markdown-it-ins](https://github.com/markdown-it/markdown-it-ins) — 下划线插入
- [markdown-it-katex](https://github.com/waylonflinn/markdown-it-katex) — 数学公式
- [markdown-it-table-of-contents](https://github.com/Oktavilla/markdown-it-table-of-contents) — TOC
- [markdown-it-task-lists](https://github.com/revin/markdown-it-task-lists) — 任务列表

**代码高亮**

- [shiki](https://github.com/shikijs/shiki) — 基于 VS Code TextMate 的代码高亮（含 markdown-it 集成）

**3D 渲染**

- [three](https://github.com/mrdoob/three.js) — WebGL 3D 渲染引擎（含 GLTFLoader / STLLoader / OBJLoader / PLYLoader / FBXLoader / 3MFLoader / ColladaLoader / TDSLoader / AMFLoader / VRMLLoader / LWOLoader / OrbitControls，直接加载所有格式）
- [@types/three](https://github.com/DefinitelyTyped/DefinitelyTyped/tree/master/types/three) — Three.js 类型定义

**表格**

- [handsontable](https://github.com/handsontable/handsontable) — Excel 风格表格组件（含 Vue 3 集成）

## 随包分发的二进制

**FFmpeg（精简自构建）**

- [ffmpeg](https://ffmpeg.org/) — 视频解码、HLS 转码与流探测（ffmpeg / ffprobe）
- 许可证：**LGPL v2.1+**。构建时使用 `--disable-gpl`，不含 libx264 / libx265 等 GPL 组件
- 构建脚本：`scripts/build-ffmpeg.sh`（即 Corresponding Source 的构建配置，源码版本见脚本内 `FFMPEG_VERSION`）
- 源码获取：https://ffmpeg.org/releases/
- H.264 编码通过系统自带的 Media Foundation 编码器（`h264_mf`）实现，不依赖第三方 GPL 库

## 前端依赖

**视频播放**

- [xgplayer](https://github.com/bytedance/xgplayer) — 字节跳动视频播放器（含 HLS 支持）

**PDF 渲染与画布**

- [pdfjs-dist](https://github.com/mozilla/pdf.js) — Mozilla PDF 渲染
- [leafer-ui](https://github.com/leaferjs/leafer) — 画布渲染引擎（含 animate / color / resize / scroll / view / viewport 插件）

**文档预览**

- [docx-preview](https://github.com/VolodymyrBaydalka/docx-preview) — DOCX 浏览器内渲染

**错误监控**

- [@sentry/vue](https://github.com/getsentry/sentry-javascript) — Sentry 错误上报（含 vite-plugin）

**开发工具**

- [vite](https://github.com/vitejs/vite) — 构建工具（含 vue / vue-jsx / static-copy 插件）
- [typescript](https://github.com/microsoft/TypeScript) — 类型系统
- [vue-tsc](https://github.com/vuejs/language-tools) — Vue 类型检查
- [vitest](https://github.com/vitest-dev/vitest) — 单元测试框架（含 @vue/test-utils）
- [jsdom](https://github.com/jsdom/jsdom) — DOM 模拟
- [sass](https://github.com/sass/dart-sass) — CSS 预处理器
- [eslint](https://github.com/eslint/eslint) — 代码检查（含 eslint-plugin-vue / @vitest/eslint-plugin）
- [prettier](https://github.com/prettier/prettier) — 代码格式化
- [npm-run-all2](https://github.com/bestguy/npm-run-all2) — 并行/串行 npm 脚本
