======================================================================
 TaskDock — Quick Start & Installation Guide (Tiếng Việt / English)
======================================================================

[TIẾNG VIỆT]

1. Chọn bản cài đặt phù hợp
   - Bản cài đặt (TaskDock_<version>_x64-setup.exe):
     Cài theo từng người dùng vào %LOCALAPPDATA%\Programs\TaskDock
     (KHÔNG cần quyền Administrator / không hiện hộp thoại UAC trên máy
     công ty Windows 11). Tự tạo shortcut Start Menu, tùy chọn Desktop
     và gỡ sạch trong Windows Installed Apps (giữ nguyên dữ liệu cục bộ
     và Private Hub).
   - Bản Portable (TaskDock-v<version>-win-x64-portable.zip):
     Giải nén vào bất kỳ thư mục nào và chạy thẳng TaskDock.exe.
     Đi kèm taskdock-cli.exe để dùng trong terminal hoặc script tự động hóa.

2. Chế độ dùng ngay trên 1 máy (KHÔNG cần GitHub) & Tách việc AI nội bộ (v0.3.0)
   - Chỉ dùng trên 1 máy tính: Mở TaskDock và dùng ngay trên SQLite cục bộ
     — không bắt buộc tạo tài khoản GitHub.
   - Kích hoạt Tách việc AI (Smart Task Intake) với AI nội bộ chuẩn OpenAI /v1:
     1) Đặt tệp ai-profile.json do quản trị viên cung cấp cùng thư mục với
        TaskDock.exe (HOẶC mở Cài đặt -> AI Nội bộ -> dán mã TDAI1:...).
     2) Dán API Key cá nhân vào ô API Key -> bấm Lưu API Key (mã hóa bằng
        Windows DPAPI tại %LOCALAPPDATA%\TaskDock\ai-secret.dpapi, không bao
        giờ ghi vào cấu hình rõ hay đồng bộ lên Git) -> bấm Kiểm tra kết nối.
     3) Bấm "Tách việc AI", dán email/chat hoặc Ctrl+V ảnh chụp màn hình ->
        rà bảng đề xuất G2 -> bấm "Lưu N việc đã chọn" (0 dữ liệu ra Cloud).
   - Tài liệu đầy đủ về AI Nội bộ & Local Agent API (127.0.0.1:47821/v1):
     https://github.com/Aleian-Cao/TaskDock/blob/main/docs/LOCAL_AI_AND_AGENT_API.md

3. (Tùy chọn) Kết nối dữ liệu nhiều máy bằng Mã đồng bộ (TD1:...)
   - Trên Máy 1 (máy chính):
     1) Tạo 1 GitHub Private Repository trống (ví dụ: TaskDock-Data).
     2) Mở TaskDock -> cửa sổ chính -> Cài đặt -> chọn thư mục Private Hub
        cục bộ & dán URL Private Repo -> Lưu thay đổi -> bấm Đồng bộ ngay.
     3) Bấm "Chép mã đồng bộ" để lấy mã TD1:... (chỉ chứa URL repo và nhánh,
        KHÔNG chứa mật khẩu hay token — an toàn gửi sang máy thứ 2).
   - Trên Máy 2 (máy cá nhân / laptop):
     1) Chạy TaskDock -> Cài đặt -> mở mục "Nối máy này vào Private Hub có sẵn".
     2) Dán mã TD1:... -> chọn thư mục lưu cục bộ (ví dụ C:\Users\<ban>\TaskDock-Data)
        và vai trò máy (personal-pc / work-pc) -> bấm "Clone & Kết nối".
     3) Đăng nhập GitHub qua cửa sổ popup của Windows (Git Credential Manager).
        Xong! Toàn bộ việc, lịch và nhật ký sẽ tự đồng bộ 2 chiều an toàn.

   Hướng dẫn chi tiết (kèm xử lý xung đột & local-vars.json):
   https://github.com/Aleian-Cao/TaskDock/blob/main/docs/GITHUB_SYNC_GUIDE.md

4. Lưu ý Windows SmartScreen (file .exe mã nguồn mở chưa ký chứng chỉ EV)
   Vì TaskDock là phần mềm mã nguồn mở phát hành miễn phí (không mua chứng
   chỉ ký số EV trả phí), Windows Defender SmartScreen có thể hiện cảnh báo
   "Windows protected your PC" ở lần chạy đầu tiên:
   - Đối chiếu mã băm SHA-256 với file SHA256SUMS.txt trên trang GitHub Release:
       Get-FileHash -Algorithm SHA256 .\TaskDock_<version>_x64-setup.exe
   - Nếu khớp 100%, bấm "More info" (Thêm thông tin) -> "Run anyway" (Vẫn chạy).

5. Yêu cầu Microsoft Edge WebView2
   Windows 11 đã cài sẵn Edge WebView2 Runtime. Nếu chạy trên bản Windows 10
   tối giản chưa có WebView2, hãy cài miễn phí "Microsoft Edge WebView2
   Evergreen Runtime" từ trang chính thức của Microsoft.

6. Phím tắt, Local Agent API, MCP Server thuần Rust & CLI
   - Ctrl+Alt+T      : Mở / đóng nhanh Popover từ bất kỳ ứng dụng nào.
   - Local Agent API : %LOCALAPPDATA%\TaskDock\local-api.json (127.0.0.1, Bearer).
   - MCP Server      : taskdock-cli.exe mcp (stdio JSON-RPC 2.0, 6 tool an toàn, không cần Python).
   - taskdock-cli.exe list --json | add | focus | unfocus | defer | done | intake | api-info | mcp | sync


----------------------------------------------------------------------

[ENGLISH]

1. Installer vs. Portable Edition
   - Windows Installer (TaskDock_<version>_x64-setup.exe):
     Per-user install to %LOCALAPPDATA%\Programs\TaskDock (no Administrator /
     UAC prompt required on locked-down Windows 11 corporate PCs). Creates
     Start Menu shortcuts, an optional Desktop shortcut, and a clean Windows
     Installed Apps uninstaller (your local database & Private Hub data stay intact).
   - Portable ZIP (TaskDock-v<version>-win-x64-portable.zip):
     Extract anywhere and run TaskDock.exe directly. Includes taskdock-cli.exe
     for terminal workflows and local automation scripts.

2. Single-PC Local Mode (No GitHub Required) & Local AI Smart Intake (v0.3.0)
   - Single-PC use: Launch TaskDock and start immediately with local SQLite —
     no GitHub account required.
   - Enable Smart Task Intake with a self-hosted OpenAI-compatible (/v1) AI gateway:
     1) Place your team's ai-profile.json next to TaskDock.exe (OR paste a
        non-secret TDAI1:... code under Settings -> Local AI).
     2) Enter your personal API key -> click Save API Key (encrypted per-user
        via Windows DPAPI at %LOCALAPPDATA%\TaskDock\ai-secret.dpapi; never
        written to plain config or synced to Git) -> click Test Connection.
     3) Click "Smart AI Intake", paste emails/chat or Ctrl+V screenshots ->
        review the G2 approval table -> click "Save N selected" (0 bytes to cloud).
   - Full Local AI & Localhost Agent API reference (127.0.0.1:47821/v1):
     https://github.com/Aleian-Cao/TaskDock/blob/main/docs/LOCAL_AI_AND_AGENT_API.md

3. (Optional) Connect Multiple PCs with a Sync Join Code (TD1:...)
   - Machine 1 (primary PC):
     1) Create an empty GitHub Private repository (e.g., TaskDock-Data).
     2) Open TaskDock -> Main Window -> Settings -> set your local Private Hub
        folder & Private Repo URL -> Save changes -> click Sync now.
     3) Click "Copy join code" to copy your TD1:... code (contains only repo
        URL & branch — ZERO passwords or tokens — safe to copy to Machine 2).
   - Machine 2 (laptop / personal PC):
     1) Launch TaskDock -> Settings -> expand "Connect to an existing Private Hub".
     2) Paste your TD1:... code -> choose a local folder (e.g. C:\Users\<you>\TaskDock-Data)
        and machine role (personal-pc / work-pc) -> click "Clone & Connect".
     3) Sign in to GitHub via the Windows Git Credential Manager popup. Done!

   Full bilingual sync guide (including local-vars.json & conflict recovery):
   https://github.com/Aleian-Cao/TaskDock/blob/main/docs/GITHUB_SYNC_GUIDE.md

4. Windows SmartScreen Note (Unsigned Open-Source Binary)
   Because this open-source release is not signed with a paid EV code-signing
   certificate, Windows Defender SmartScreen may display "Windows protected
   your PC" on first launch:
   - Verify the SHA-256 checksum against SHA256SUMS.txt on GitHub Releases:
       Get-FileHash -Algorithm SHA256 .\TaskDock_<version>_x64-setup.exe
   - Once verified, click "More info" -> "Run anyway".

5. Microsoft Edge WebView2 Requirement
   Windows 11 ships with Edge WebView2 Runtime pre-installed. On stripped
   Windows 10 images without WebView2, install the free Microsoft Edge
   WebView2 Evergreen Runtime from Microsoft.

6. Shortcuts, Local Agent API, Pure-Rust MCP Server & CLI
   - Ctrl+Alt+T      : Toggle Quick Popover from anywhere.
   - Local Agent API : %LOCALAPPDATA%\TaskDock\local-api.json (127.0.0.1, Bearer).
   - MCP Server      : taskdock-cli.exe mcp (stdio JSON-RPC 2.0, 6 safe tools, zero Python required).
   - taskdock-cli.exe list --json | add | focus | unfocus | defer | done | intake | api-info | mcp | sync
