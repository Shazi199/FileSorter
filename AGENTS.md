# AGENTS.md

FileSorter：本地桌面 GUI 应用，帮助使用 SD 卡 / U 盘在 MP3 播放器或车载音乐上重排音乐文件。
技术栈为 Rust + egui/eframe（纯 Rust 桌面界面，不含 Web 前端），仅面向 Windows。

## Prerequisites

- Rust stable 工具链：`rustup` + `cargo` / `rustc` / `rustfmt` / `clippy`
- 链接器二选一：安装 Visual Studio Build Tools（提供 `link.exe`），或使用 `stable-x86_64-pc-windows-gnu` 工具链（Rust ≥ 1.78 自带 `rust-lld`）
- egui/eframe 为纯 Rust，无额外 C 依赖；OpenGL 运行时由系统 `opengl32.dll` 提供
- Git 已就绪；可选安装 `gh`（开 PR）、`cargo-bundle`（打包 exe/msi）

## Setup commands

- 安装依赖: `cargo fetch`（首次 `cargo build` 会自动拉取依赖）
- 开发运行: `cargo run`
- 构建: `cargo build`（发布版 `cargo build --release`）
- 测试: `cargo test`
- Lint: `cargo clippy --all-targets -- -D warnings`
- 格式化: `cargo fmt --all`（CI 检查用 `cargo fmt --all -- --check`）
- 文档: `cargo doc --no-deps --open`

## 打包单 exe

- 产物：`cargo build --release` → `target/release/filesorter.exe`（约 11 MB）
- `.cargo/config.toml` 开了 `-C target-feature=+crt-static`，静态链接 CRT，**产物不依赖 VC++ 运行库**（不 import `VCRUNTIME140.dll` 和 `api-ms-win-crt-*`），只剩 Windows 自带系统 DLL，可以单独拷走双击运行
- 指定 target 构建用 `cargo build --release --target x86_64-pc-windows-msvc`；cargo 在指定 `--target` 时只读 `target.<triple>.rustflags`，所以 config 里两处都写了同一组 flags
- 验证依赖：`dumpbin /dependents target\release\filesorter.exe`，只应看到 kernel32/user32/gdi32/opengl32 等系统 DLL
- 打包产物不进 git：`.gitignore` 已忽略 `/dist/`

## Project layout

- `src/main.rs` — 应用入口：创建 egui 窗口并进入事件循环
- `src/lib.rs` — 库根，导出 `core` / `fsops` / `audio` / `ui`
- `src/core/` — 纯逻辑层：曲目模型、编号前缀、时间序列、扩展名清单、`.sortinfo` 格式；不依赖 GUI 与 IO
- `src/fsops/` — 文件系统层：驱动器枚举、目录扫描、隐藏属性、整理动作的执行
- `src/audio/` — 播放层：rodio 单实例播放，无法解码的格式回退系统默认程序
- `src/ui/` — eframe 界面层：`app`（状态机与后台任务）、`drives`、`browser`、`tracks`、`methods`
- `tests/` — 集成测试（`common/mod.rs` 提供临时目录工具，`organize.rs` 覆盖整理流程）
- `doc/` — 需求与设计文档
- eframe 0.38 约定：绘制入口是 `App::ui(&mut egui::Ui, &mut eframe::Frame)`（不再是 `update`）；面板统一为 `egui::Panel::top/bottom/left/right` 与 `egui::CentralPanel`，`show()` 均接收 `&mut Ui`

### egui 0.38 踩坑清单（改界面前必读）

这几条都会表现为「界面看不清或错位」，改 UI 时不要再踩：

1. **每个 `ScrollArea` 都必须给 `.id_salt(..)`**：`ScrollArea` 默认用固定 salt `"scroll_area"` 生成 ID，同一作用域内出现第二个滚动区会直接 panic（`check_for_id_clash`），报错文本把界面整个盖住——这是「界面花掉」最常见的原因。
2. **`App::clear_color` 默认是深色**：eframe 默认返回 `rgba(12,12,12,180)`，浅色主题下主区变成「黑底黑字」。必须覆盖成 `visuals.window_fill().to_normalized_gamma_f32()`。
3. **面板不会收缩父 `Ui`**：`egui::Panel::show` 内部走 `new_child`，兄弟面板会互相重叠。本项目不用 Panel，改用 `ui.new_child(UiBuilder::new().id_salt(..).max_rect(rect).layout(..))` 手工切矩形分栏（侧栏 / 主区 / 曲目区 / 状态栏）。
4. **ScrollArea 内容会继承父级布局**：内容要用 `ui.vertical(|ui| { .. })` 包一层，强制竖排，否则元素会横着排出去。
5. **`Layout::bottom_up` 会把光标推到最底部**，后续内容画到窗口外。底部状态栏要用显式矩形贴底，不要用 bottom_up。
6. **`add_sized` 会把内容居中**（内部是 `Layout::centered_and_justified`），`Label::halign` 只影响 galley 内部对齐、不能让标签填满单元格。要左对齐就用 `egui::Grid` 做表格（Grid 强制 `halign=LEFT`、列宽自动对齐）。
7. **固定列宽必须自适应**：窗口变窄时固定宽度会把右侧按钮挤出可视区。本项目文件名列按 `ui.available_width()` 动态算，并留出按钮区的固定宽度。
8. **浅色主题 + 放大字号**：目标用户是普通用户，egui 默认深色主题的灰色文字对比度太低。用 `ctx.set_theme(ThemePreference::Light)` + `style_mut_of` 放大 `TextStyle::Body/Button` 字号。

## Windows 7 兼容分支

- 分支：`feature/win7-compat`，工具链固定 1.77（见 `rust-toolchain.toml`）
- 为什么新版跑不了：Rust 1.78 起标准库静态导入 `api-ms-win-core-synch-l1-2-0.dll`（Win8 才有的 API 集合），Win7 上程序在加载阶段就失败；egui/eframe 0.38 的 MSRV 是 1.95，也用不了
- 依赖栈降级到 egui/eframe 0.29.1 + winit 0.30 + rodio 0.19，`Cargo.lock` 里锁了一批 MSRV 兼容版本，别随便 `cargo update`
- 渲染走 glow（OpenGL）后端：wgpu 的 DX12 后端需要 Windows 10；egui_glow 0.29 支持 GLSL 1.20，即 OpenGL 2.0 起步
- 中文靠系统字体：egui 0.29 没有系统字体支持（egui 0.31 才有），启动时从 `%WINDIR%\Fonts` 读 simhei.ttf 等注册成后备字体
- 不再用 `windows` crate：`fsops/winapi.rs` 直接声明 kernel32 函数，避免 `windows-result` 把 WinRT API 集合链进来
- 构建：`cargo build --release` → `target/release/filesorter.exe`，只依赖 Windows 系统 DLL（无 VCRUNTIME140.dll、无 api-ms-win-*）
- 已知差异：应用内播放用 rodio 0.19，只支持 mp3/wav/flac/vorbis，aac/m4a 会回退到系统默认播放器

## 领域约定（改动相关代码前务必了解）

- **目录项顺序只在 FAT/exFAT 生效**：靠"移入工作目录内的临时目录再按目标顺序移回"实现。NTFS 按文件名排序，该技巧无效，遇到 NTFS 必须跳过并提示用户改用编号或时间。
- **整理后必须自检**：用 `fsops::scan::physical_order` 读回目录项物理顺序与目标顺序比对，不一致时要如实告知用户"目录顺序没生效"，不能谎报成功（部分文件系统会复用已删除的目录项槽位）。
- **时间步长固定 2 秒**：FAT32 的写时间分辨率是 2 秒，步长更小会让相邻文件时间戳相同。
- **exFAT 没有创建时间**：`File::set_times` 带创建时间会失败，代码要退回"只写修改时间"并提示用户。
- **删除是标记式 + 真删除**：列表里只打标记，执行前弹二次确认，确认后真正删文件；没有回滚功能，删除前不做原名/原时间存档。
- **编号前缀三位补零**（`001-`），执行时先剥离旧前缀再写新前缀，保证可重复执行不叠加。
- **`.sortinfo` 实时自动写**：用户每次改动后 500ms 防抖写入工作目录下的隐藏文件，不需要任何按钮；里面只存顺序、删除标记、整理方式开关与扩展名清单。
- **播放是单实例**：播新的自动停旧的；symphonia 不支持 WMA/ASF，这类格式回退到系统默认程序打开（此时无法再停止）。
- **执行过程不可中断**：后台线程跑，带进度回调；任何一步失败都必须保证"文件不丢"，并把失败文件留在原处或明确告知用户去哪取。

## Code style

- 遵循 rustfmt 默认格式，提交前执行 `cargo fmt --all`
- Clippy 零警告：CI 使用 `cargo clippy --all-targets -- -D warnings`
- 命名：类型与枚举用 `PascalCase`，函数与变量用 `snake_case`
- 公开 API 写 `///` 文档注释，说明行为与边界条件
- 注释和文档使用中文，crate 名、框架名等术语保留英文原词
- `src/core/` 层不得引用 `egui` / `eframe`；`src/fsops/` 与 `src/core/` 同理，保持可单测
- 用户可见文案用中文，且要让没有软件知识的用户看得懂（给结论、给下一步建议）

## Testing instructions

- 单元测试: `cargo test`（Rust 内置 `#[test]`，与实现同文件放 `#[cfg(test)] mod tests`）
- 集成测试: `cargo test --test organize`（置于 `tests/`，只用合成文件与临时目录）
- 新行为必须补测试，参考已有 `#[cfg(test)] mod tests` 与 `tests/organize.rs` 的写法
- 提交前需通过：`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`
- 目录项物理顺序的效果无法在 NTFS 上断言，属于人工验收项（需真实 FAT32/exFAT 介质）

## PR & commit conventions

- 从 `master` 切出特性分支，不直接推送 `master`（用户明确要求直推时除外）
- 提交信息用 conventional commits：`feat:` / `fix:` / `docs:` / `refactor:` / `test:`
- 推送后用 `gh pr create` 开 PR，CI 绿灯后合入
- 仓库尚未配置 CI，推送前务必在本地跑通上述三条命令

## Security

- 整理操作会改动用户文件：执行前必须有二次确认弹窗，列出将被删除的文件名；用户确认后才动文件
- 不提交真实用户目录内容、文件名样例等隐私数据；测试数据用合成文件，放在临时目录里
- 路径处理统一使用 `Path` / `PathBuf`，避免字符串拼接引发目录穿越风险
- 临时目录 `.filesorter_tmp` 必须与目标文件同卷（建在工作目录内），用完立即删除；失败时要把文件留在原处并告知用户位置
- `.env`、本地配置与密钥不得提交
