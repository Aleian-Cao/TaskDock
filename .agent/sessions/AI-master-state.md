# AI-master-state — TaskDock (Product Seat 1) — rewrite 2026-12-30 — v0.3.0 Smart AI Intake & Local Agent API

## Đọc theo thứ tự
1. PROJECT_MAP.md                       ← toàn cảnh sản phẩm v0.3.0, kiến trúc & backlog v0.4.0
2. AGENTS.md                            ← ranh giới Ghế 1 (Product) vs Ghế 2 (Personal Task Ops) & luật M23
3. .agent/logs/2026-12-30.md            ← nhật ký phát hành v0.2.0, Master Guard M23 và phát triển v0.3.0
4. docs/LOCAL_AI_AND_AGENT_API.md       ← đặc tả AI Nội bộ (TDAI1/DPAPI/Redactor), Local Agent API & CLI v0.3.0
5. docs/GITHUB_SYNC_GUIDE.md            ← hợp đồng đồng bộ đa máy TD1:... & Private Hub (tùy chọn)

## Trạng thái hiện tại (delta chưa vào file chung)
- Nhánh `feat/v0.3-dev` triển khai trọn bộ **TaskDock v0.3.0**: Smart Task Intake (Text + `Ctrl+V` Vision `<= 1280px` + bảng duyệt G2), bảo mật NDA nhiều lớp (`private_ai_only`, LAN→WAN, `[REDACTED_SECRET]`, Windows DPAPI `ai-secret.dpapi`), nạp cấu hình nhóm không chứa khóa (`ai-profile.json` / `TDAI1:...`), chế độ 1 máy không cần GitHub, Local Agent REST API (`127.0.0.1:47821/v1`, Bearer, không CORS, chặn `DELETE`/shell `/run`), và nâng cấp `taskdock-cli` (`focus`/`unfocus`/`defer`/`intake`/`api-info`).
- Tài liệu công khai (`docs/LOCAL_AI_AND_AGENT_API.md`, `docs/ARCHITECTURE.md`, `README.md`, `tools/README_INSTALL.txt`, `tools/build_release.ps1`, `tools/installer.nsi`) đã cập nhật chuẩn `v0.3.0` và sạch 100% thông tin nội bộ.
- Chờ cổng kiểm chứng độc lập hoàn tất `cargo test`, `npm test`, ảnh chụp Edge headless, quét rò rỉ Public Hub (`0` hits), `master_guard preflight` (`STATUS: READY`) và xuất GitHub Release `v0.3.0`.

## Quyết định chờ Owner
- Xác nhận phát hành GitHub Release `v0.3.0` sau khi cổng kiểm chứng báo PASS, và chọn ưu tiên đầu tiên cho `v0.4.0` (Update Checker opt-in hay MCP adapter qua Local Agent API).

## Việc đầu tiên của phiên sau
- Chạy `python -I -X utf8 .githooks/master_guard_fallback.py preflight --repo .` (xác nhận `STATUS: READY`, `drift = 0`), kiểm tra phản hồi dùng thật `v0.3.0` (Smart Task Intake Vision + Local Agent API từ các ghế AI-master) trước khi mở nhánh `v0.4.0`.

## Luật bất biến khi mở lại phiên
- Ghế này CHỈ phát triển sản phẩm `TaskDock` (Public Hub); tuyệt đối không ghi dữ liệu cá nhân, URL/IP nội bộ, tên tổ chức hay API key vào kho công khai.
- Luôn đặt `$env:CARGO_HTTP_MULTIPLEXING='false'` trước `cargo`; cấm `--no-verify` hay vượt rào hooks.
