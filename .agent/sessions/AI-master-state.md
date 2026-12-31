# AI-master-state — TaskDock (Product Seat 1) — rewrite 2026-12-31 — v0.4.0 Released

## Đọc theo thứ tự
1. PROJECT_MAP.md                       ← toàn cảnh sản phẩm `v0.4.0`, kiến trúc `mcp.rs` & backlog `v0.5.0`
2. AGENTS.md                            ← ranh giới Ghế 1 (Product) vs Ghế 2 (Personal Task Ops) & luật M23
3. .agent/logs/2026-12-31.md            ← nhật ký triển khai `taskdock-cli mcp` và phát hành `v0.4.0`
4. docs/LOCAL_AI_AND_AGENT_API.md       ← đặc tả AI Nội bộ, Local Agent API & MCP stdio server `taskdock-cli mcp`
5. docs/GITHUB_SYNC_GUIDE.md            ← hợp đồng đồng bộ đa máy TD1:... & Private Hub (tùy chọn)

## Trạng thái hiện tại (delta chưa vào file chung)
- **TaskDock `v0.4.0`** đã merge lên `main`, kiểm chứng độc lập PASS 100% (`SCHEMA_EXACT`, `0` token leak, khóa biên cụm `--cluster-config` chặn xuyên cụm), chạy Chốt 3 `release-check`, đóng gói NSIS `.exe` + Portable `.zip` + `SHA256SUMS.txt`, xuất GitHub Release `v0.4.0`, và cài đặt ổn định vào `%LOCALAPPDATA%\Programs\TaskDock\` (gồm cả `TaskDock.exe` lẫn `taskdock-cli.exe`).
- Điểm nổi bật `v0.4.0`: MCP stdio server thuần Rust (`taskdock-cli mcp`, 6 tool chuẩn, không cần Python, `no_proxy` loopback `127.0.0.1`, dedup, khóa cụm, SQLite fallback/fail-open) + giao diện Anti-AI-UI mật độ cao đã dọn sạch `Sparkles` và card lồng card.

## Quyết định chờ Owner
- Chuyển cấu hình MCP (Antigravity / Claude Code / Codex) 1 lần sang đường dẫn cố định `%LOCALAPPDATA%\Programs\TaskDock\taskdock-cli.exe` `["mcp"]` khi thuận tiện, và chọn ưu tiên đầu tiên cho `v0.5.0` (Update Checker opt-in hay Winget manifest).

## Việc đầu tiên của phiên sau
- Chạy `python -I -X utf8 .githooks/master_guard_fallback.py preflight --repo .` (xác nhận `STATUS: READY`, `drift = 0`), mở nhánh `feat/v0.5-*` khi bắt đầu tính năng mới.

## Luật bất biến khi mở lại phiên
- Ghế này CHỈ phát triển sản phẩm `TaskDock` (Public Hub); tuyệt đối không ghi dữ liệu cá nhân, URL/IP nội bộ, tên tổ chức hay API key vào kho công khai, không đụng sang kho quản trị trung tâm hay tệp cấu hình MCP của IDE.
- Luôn đặt `$env:CARGO_HTTP_MULTIPLEXING='false'` trước `cargo`; cấm `--no-verify` hay vượt rào hooks.
