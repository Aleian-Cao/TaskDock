======================================================================
 TaskDock — Quick Start & Installation Guide (Tiếng Việt / English)
======================================================================

[TIẾNG VIỆT]

1. Chọn bản cài đặt phù hợp
   - Bản cài đặt (TaskDock_<version>_x64-setup.exe):
     Cài theo từng người dùng vào %LOCALAPPDATA%\Programs\TaskDock
     (KHÔNG cần quyền Administrator / không hiện hộp thoại UAC trên máy
     công ty Windows 11). Tự tạo shortcut Start Menu, tùy chọn Desktop
     và gỡ sạch trong Windows Installed Apps (giữ nguyên dữ liệu Private Hub).
   - Bản Portable (TaskDock-v<version>-win-x64-portable.zip):
     Giải nén vào bất kỳ thư mục nào và chạy thẳng TaskDock.exe.
     Đi kèm taskdock-cli.exe để dùng trong terminal hoặc script tự động hóa.

2. Kết nối dữ liệu nhiều máy bằng Mã đồng bộ (TD1:...)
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

3. Lưu ý Windows SmartScreen (file .exe mã nguồn mở chưa ký chứng chỉ EV)
   Vì TaskDock là phần mềm mã nguồn mở phát hành miễn phí (không mua chứng
   chỉ ký số EV trả phí), Windows Defender SmartScreen có thể hiện cảnh báo
   "Windows protected your PC" ở lần chạy đầu tiên:
   - Đối chiếu mã băm SHA-256 với file SHA256SUMS.txt trên trang GitHub Release:
       Get-FileHash -Algorithm SHA256 .\TaskDock_<version>_x64-setup.exe
   - Nếu khớp 100%, bấm "More info" (Thêm thông tin) -> "Run anyway" (Vẫn chạy).

4. Yêu cầu Microsoft Edge WebView2
   Windows 11 đã cài sẵn Edge WebView2 Runtime. Nếu chạy trên bản Windows 10
   tối giản chưa có WebView2, hãy cài miễn phí "Microsoft Edge WebView2
   Evergreen Runtime" từ trang chính thức của Microsoft.

5. Phím tắt & CLI
   - Ctrl+Alt+T : Mở / đóng nhanh Popover từ bất kỳ ứng dụng nào.
   - taskdock-cli.exe list --json | add | done | sync --json


----------------------------------------------------------------------

[ENGLISH]

1. Installer vs. Portable Edition
   - Windows Installer (TaskDock_<version>_x64-setup.exe):
     Per-user install to %LOCALAPPDATA%\Programs\TaskDock (no Administrator /
     UAC prompt required on locked-down Windows 11 corporate PCs). Creates
     Start Menu shortcuts, an optional Desktop shortcut, and a clean Windows
     Installed Apps uninstaller (your Private Hub data is never deleted).
   - Portable ZIP (TaskDock-v<version>-win-x64-portable.zip):
     Extract anywhere and run TaskDock.exe directly. Includes taskdock-cli.exe
     for terminal workflows and local automation scripts.

2. Connect Multiple PCs with a Sync Join Code (TD1:...)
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

3. Windows SmartScreen Note (Unsigned Open-Source Binary)
   Because this open-source release is not signed with a paid EV code-signing
   certificate, Windows Defender SmartScreen may display "Windows protected
   your PC" on first launch:
   - Verify the SHA-256 checksum against SHA256SUMS.txt on GitHub Releases:
       Get-FileHash -Algorithm SHA256 .\TaskDock_<version>_x64-setup.exe
   - Once verified, click "More info" -> "Run anyway".

4. Microsoft Edge WebView2 Requirement
   Windows 11 ships with Edge WebView2 Runtime pre-installed. On stripped
   Windows 10 images without WebView2, install the free Microsoft Edge
   WebView2 Evergreen Runtime from Microsoft.

5. Shortcuts & CLI
   - Ctrl+Alt+T : Toggle Quick Popover from anywhere.
   - taskdock-cli.exe list --json | add | done | sync --json
