# Silto 项目架构

Silto 是一个 macOS 菜单栏 Todo 与便签应用。

## 技术栈

- **桌面端**：Tauri 2.x + Rust
- **前端**：Vue 3 + TypeScript + Vite
- **编辑器**：TipTap
- **样式**：Tailwind CSS
- **数据存储**：SQLite（SQLx）
- **设置存储**：Tauri Store Plugin

## 项目结构

### Rust 后端

- `src-tauri/src/models.rs`：Todo、Note 和 Settings 数据模型
- `src-tauri/src/commands.rs`：前端调用的 Tauri 命令
- `src-tauri/src/db.rs`：SQLite 连接和 schema migration
- `src-tauri/src/migration.rs`：旧 `store.json` 数据导入
- `src-tauri/src/tray.rs`：系统托盘和窗口定位
- `src-tauri/src/notification.rs`：提醒轮询和系统通知

### Vue 前端

- `src/components/`：页面和 UI 组件
- `src/composables/`：共享数据状态和 Tauri 调用
- `src/lib/`：富文本消毒等工具函数
- `src/types/`：前后端共享的数据结构定义

## 数据流

列表或编辑器组件通过 composable 调用 Tauri command。Rust command 使用 SQLx 访问 SQLite，并将保存后的完整记录返回给前端。Todo 和 Note 的保存请求按记录 ID 串行化，避免自动保存请求乱序覆盖。

设置仍通过 Tauri Store Plugin 写入 `store.json`。旧版本中的 Todo 和 Note 会在首次启动时从同一文件导入 SQLite。

## 数据库迁移

SQLite 使用 `PRAGMA user_version` 记录 schema 版本。初始化过程在事务中创建表，并为旧数据库补充 `todos.notified` 字段和 `app_metadata` 表。当前 schema 版本为 3。

旧 `store.json` 导入在单独事务中执行。任何一条记录失败都会回滚整批导入，避免留下部分迁移结果。导入完成后会写入 `app_metadata.legacy_store_migrated`，保证迁移幂等。

## 窗口和主题

主窗口和 popup 都是独立 WebviewWindow。macOS 上优先使用原生 Liquid Glass，失败时回退到 Vibrancy。主题通过 CSS `.dark` 类、窗口主题和原生材质同步更新。

## 安全边界

TipTap 内容在列表、Popup 和详情预览展示前统一经过 DOMPurify 消毒。CSP 在 `src-tauri/tauri.conf.json` 中限制脚本、资源和网络来源。

## 开发检查

```bash
pnpm install --frozen-lockfile
pnpm build

cd src-tauri
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
cargo check --locked
```
