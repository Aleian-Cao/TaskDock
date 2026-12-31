# AI-master-state — TaskDock (Product Seat 1) — rewrite 2026-12-31 — v0.4.1 Released

## Đọc theo thứ tự
1. PROJECT_MAP.md                       ← toàn cảnh sản phẩm `v0.4.1`, kiến trúc `mcp.rs` & backlog `v0.5.0`
2. AGENTS.md                            ← ranh giới Ghế 1 (Product) vs Ghế 2 (Personal Task Ops) & luật M23
3. .agent/logs/2026-12-31.md            ← nhật ký `taskdock-cli mcp`, nút `×` Bỏ qua, Settings 2 cột & phát hành `v0.4.1`
4. docs/LOCAL_AI_AND_AGENT_API.md       ← đặc tả AI Nội bộ, Local Agent API & MCP stdio server `taskdock-cli mcp`
5. docs/GITHUB_SYNC_GUIDE.md            ← hợp đồng đồng bộ đa máy TD1:... & Private Hub (tùy chọn)

## Trạng thái hiện tại (delta chưa vào file chung)
- **TaskDock `v0.4.1`** đã chốt trọn bộ 5 điểm review UI + nút `×` Bỏ qua/Không làm (chặn tạo lại task zombie trên MCP) + Settings 2 cột tràn khung (kèm khối chép cấu hình MCP & đổi giao diện/ngôn ngữ tức thì) + sửa việc nội tuyến (`Pencil`) + xem trước ghi chú ở `1240px` + header Popover 1 dòng + lọc trạng thái Nhật ký + CTA xanh Dark Mode (`5.17:1` WCAG AA).
- Đã kiểm Chốt 3 `release-check --version 0.4.1`, merge `main`, xuất GitHub Release `v0.4.1` (NSIS `.exe` + Portable `.zip` + `SHA256SUMS.txt`) và cài cố định vào `%LOCALAPPDATA%\Programs\TaskDock\` (`TaskDock.exe` + `taskdock-cli.exe`).

## Quyết định chờ Owner
- Chọn ưu tiên mở đầu `v0.5.0` (Update Checker opt-in, multi-PC soak test hay Winget manifest).

## Việc đầu tiên của phiên sau
- Chạy `python -I -X utf8 .githooks/master_guard_fallback.py preflight --repo .` (xác nhận `STATUS: READY`, `drift = 0`), mở nhánh `feat/v0.5-*` khi bắt đầu tính năng mới.

## Luật bất biến khi mở lại phiên
- Ghế này CHỈ phát triển sản phẩm `TaskDock` (Public Hub); tuyệt đối không ghi dữ liệu cá nhân, URL/IP nội bộ, tên tổ chức hay API key vào kho công khai, không đụng sang kho quản trị trung tâm hay tệp cấu hình MCP của IDE.
- Luôn đặt `$env:CARGO_HTTP_MULTIPLEXING='false'` trước `cargo`; cấm `--no-verify` hay vượt rào hooks.
