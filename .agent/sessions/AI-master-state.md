# AI-master-state — TaskDock (Product Seat 1) — rewrite 2026-12-31 — v0.4.0 Native Rust MCP Server

## Đọc theo thứ tự
1. PROJECT_MAP.md                       ← toàn cảnh sản phẩm, kiến trúc `mcp.rs` & backlog `v0.4.0`
2. AGENTS.md                            ← ranh giới Ghế 1 (Product) vs Ghế 2 (Personal Task Ops) & luật M23
3. .agent/logs/2026-12-31.md            ← nhật ký vá doc `v0.3.0` và triển khai `taskdock-cli mcp` (`v0.4.0`)
4. docs/LOCAL_AI_AND_AGENT_API.md       ← đặc tả AI Nội bộ, Local Agent API & MCP stdio server `taskdock-cli mcp`
5. docs/GITHUB_SYNC_GUIDE.md            ← hợp đồng đồng bộ đa máy TD1:... & Private Hub (tùy chọn)

## Trạng thái hiện tại (delta chưa vào file chung)
- Nhánh `feat/v0.4-mcp` (rẽ từ `feat/v0.3-dev` sau commit `a7971be`) đã hoàn tất **MCP stdio server thuần Rust** (`crates/taskdock-core/src/mcp.rs` + lệnh `taskdock-cli mcp`), sạch 100% thông tin nội bộ, không cần Python.
- Tương thích trọn vẹn hợp đồng 6 tool (`taskdock_health`, `taskdock_today`, `taskdock_upsert`, `taskdock_done`, `taskdock_weekly_review`, `taskdock_sync`), chỉ nối loopback `127.0.0.1` (`no_proxy`, đọc động `local-api.json`, tự theo token xoay, 0 rò token), không có `DELETE`/shell `/run`, chống trùng `upsert`, khóa biên cụm trên `done` + cờ khóa máy chủ `--cluster` / `--cluster-config`, và tự dự phòng SQLite WAL / fail-open `OFFLINE`.
- Binary phát hành `target/release/taskdock-cli.exe` đã biên dịch và kiểm chứng qua `cargo test` + smoke test stdio JSON-RPC trực tiếp với `TaskDock.exe` đang chạy.

## Quyết định chờ Owner
- Nghiệm thu `D:\TaskDock\target\release\taskdock-cli.exe mcp`, xác nhận chuyển `command` trong cấu hình MCP từ bản Python sang binary Rust khi sẵn sàng, và chốt thời điểm đóng gói phát hành `v0.4.0` (kèm UI Anti-AI-UI đã xong).

## Việc đầu tiên của phiên sau
- Chạy `python -I -X utf8 .githooks/master_guard_fallback.py preflight --repo .` (xác nhận `STATUS: READY`, `drift = 0`), merge `feat/v0.4-mcp` khi Owner chốt và đóng gói phát hành `v0.4.0` (hoặc tiếp tục Update Checker opt-in).

## Luật bất biến khi mở lại phiên
- Ghế này CHỈ phát triển sản phẩm `TaskDock` (Public Hub); tuyệt đối không ghi dữ liệu cá nhân, URL/IP nội bộ, tên tổ chức hay API key vào kho công khai, không đụng sang kho quản trị trung tâm hay tệp cấu hình MCP của IDE.
- Luôn đặt `$env:CARGO_HTTP_MULTIPLEXING='false'` trước `cargo`; cấm `--no-verify` hay vượt rào hooks.
