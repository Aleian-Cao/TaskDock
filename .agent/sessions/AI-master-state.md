# AI-master-state — TaskDock (Product Seat 1) — rewrite 2026-12-30 — v0.2.0 + Master Guard M23

## Đọc theo thứ tự
1. PROJECT_MAP.md                       ← toàn cảnh sản phẩm, kiến trúc 4 tầng & backlog v0.3.0
2. AGENTS.md                            ← ranh giới Ghế 1 (Product) vs Ghế 2 (Personal Task Ops) & luật M23
3. .agent/logs/2026-12-30.md            ← nhật ký phát hành v0.2.0 và cài Master Guard M23
4. docs/GITHUB_SYNC_GUIDE.md            ← hợp đồng đồng bộ đa máy TD1:... & Private Hub

## Trạng thái hiện tại (delta chưa vào file chung)
- Bản phát hành `v0.2.0` đã xuất lên GitHub Releases (`Aleian-Cao/TaskDock`) kèm NSIS setup, Portable ZIP và `SHA256SUMS.txt`.
- Bộ quản trị Master Guard M21/M23 (4 tệp chuẩn + dual `.githooks/pre-commit` Public-safe) đã cài xong và sẵn sàng phát triển tiếp trên nhánh `feat/v0.3-dev`.
- Kiểm thử mốc `v0.2.0`: `cargo test` `8/8` unit + `5/5` integration PASS; `web` `273` khóa VI↔EN, `54/54` WCAG AA, `9,131/9,131` ngày lễ VN PASS.

## Quyết định chờ Owner
- Chọn ưu tiên đầu tiên cho `v0.3.0`: thêm lệnh `taskdock-cli focus/unfocus/defer` cho Ghế 2 hay bổ sung kiểm tra bản cập nhật GitHub Releases trong app.

## Việc đầu tiên của phiên sau
- Chạy `master_guard.py preflight --repo .` (xác nhận `STATUS: READY`, `drift = 0`), kiểm tra phản hồi dùng thật `v0.2.0` của Owner (đặc biệt luồng nối Máy 2 bằng `TD1:...`), rồi mở wave đầu tiên của `v0.3.0` trên nhánh `feat/v0.3-dev`.

## Luật bất biến khi mở lại phiên
- Ghế này CHỈ phát triển sản phẩm `TaskDock`; không ghi dữ liệu việc cá nhân hay đường dẫn máy cục bộ vào Public repo.
- Luôn đặt `$env:CARGO_HTTP_MULTIPLEXING='false'` trước `cargo`; cấm `--no-verify` hay vượt rào hooks.
