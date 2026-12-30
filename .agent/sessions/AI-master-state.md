# AI-master-state — TaskDock (Product Seat 1) — rewrite 2026-12-30 — v0.3.0 Smart AI Intake & Local Agent API

## Đọc theo thứ tự
1. PROJECT_MAP.md                       ← toàn cảnh sản phẩm v0.3.0, kiến trúc & backlog v0.4.0
2. AGENTS.md                            ← ranh giới Ghế 1 (Product) vs Ghế 2 (Personal Task Ops) & luật M23
3. .agent/logs/2026-12-30.md            ← nhật ký phát hành v0.2.0, Master Guard M23 và phát triển v0.3.0
4. docs/LOCAL_AI_AND_AGENT_API.md       ← đặc tả AI Nội bộ (TDAI1/DPAPI/Redactor), Local Agent API & CLI v0.3.0
5. docs/GITHUB_SYNC_GUIDE.md            ← hợp đồng đồng bộ đa máy TD1:... & Private Hub (tùy chọn)

## Trạng thái hiện tại (delta chưa vào file chung)
- **TaskDock v0.3.0** đã phát hành lên GitHub (`Aleian-Cao/TaskDock` tag `v0.3.0`, NSIS `.exe` + Portable `.zip` + `SHA256SUMS.txt`).
- Nhánh `feat/v0.3-dev` vừa hoàn tất đợt dọn **Anti-AI-UI & Information Density** sau kiểm tra thực tế của Owner: xóa toàn bộ `Sparkles` + thêm luật cấm vào `web/scripts/check-contracts.mjs`, nén `SettingsTab.tsx` xuống 1 bảng phẳng `divide-y` gọn trong 1 màn hình (`scrollRatio = 1.0`, cấu hình nâng cao thu gọn trong `<details>`), nén `SmartIntakeModal.tsx` thành bảng phẳng không card lồng card và bỏ badge `confidence` pastel, sửa tràn/cắt chữ dropdown ở cả `1280px` và `375px`, giữ nguyên 100% token INS Mode, cổng G2 và kiểm soát bảo mật NDA/DPAPI.
- Bản `target/release/TaskDock.exe` đã biên dịch lại và chạy thật kèm Local Agent API (`127.0.0.1:47821/v1`).

## Quyết định chờ Owner
- Sau khi kiểm tra giao diện mới trên `TaskDock.exe` đang ghim taskbar, chốt có đóng gói phát hành `v0.3.1` (NSIS + Portable) lên GitHub Release không, và chọn hạng mục mở đầu `v0.4.0` (Update Checker opt-in hay MCP adapter).

## Việc đầu tiên của phiên sau
- Chạy `python -I -X utf8 .githooks/master_guard_fallback.py preflight --repo .` (xác nhận `STATUS: READY`, `drift = 0`), kiểm tra phản hồi dùng thật `v0.3.0` (Smart Task Intake Vision + Local Agent API từ các ghế AI-master) trước khi mở nhánh `v0.4.0`.

## Luật bất biến khi mở lại phiên
- Ghế này CHỈ phát triển sản phẩm `TaskDock` (Public Hub); tuyệt đối không ghi dữ liệu cá nhân, URL/IP nội bộ, tên tổ chức hay API key vào kho công khai.
- Luôn đặt `$env:CARGO_HTTP_MULTIPLEXING='false'` trước `cargo`; cấm `--no-verify` hay vượt rào hooks.
