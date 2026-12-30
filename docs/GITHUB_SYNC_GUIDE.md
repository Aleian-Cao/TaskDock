# Hướng dẫn Đồng bộ Nhiều Máy qua GitHub Private Repo / Multi-Device GitHub Sync Guide

> [Tiếng Việt](#tieng-viet) · [English](#english)
>
> *Dùng trên 1 máy công ty và chỉ cần **Tách việc AI nội bộ**? Bạn không bắt buộc tạo tài khoản GitHub — xem [LOCAL_AI_AND_AGENT_API.md](LOCAL_AI_AND_AGENT_API.md).*

---

<a id="tieng-viet"></a>
## Tiếng Việt

### 1. Vì sao nên dùng GitHub Private Repo (Kiến trúc 2-Hub)?

TaskDock tách hoàn toàn **mã nguồn công khai** (`TaskDock`) khỏi **dữ liệu cá nhân của bạn** (một kho **GitHub Private Repository** riêng, ví dụ `TaskDock-Data`):

- **Miễn phí 100%, không cần tự thuê server:** GitHub cho tạo kho Private miễn phí không giới hạn, không lo phí cloud hàng tháng hay sập máy chủ trung gian.
- **Offline-first (làm việc cả khi mất mạng):** Dữ liệu đọc/ghi tức thì trên **SQLite WAL** cục bộ. Khi có mạng, TaskDock tự đồng bộ an toàn qua Git.
- **An toàn & có lịch sử truy vết đầy đủ:** Mọi thay đổi đều được lưu trong lịch sử Git, có bộ quét bí mật chặn lộ khóa/token trước khi commit, không bao giờ dùng `git push --force`.
- **Sạch đường dẫn từng máy:** Đường dẫn cục bộ của máy công ty (`work-pc`) và máy cá nhân (`personal-pc`) nằm trong `local-vars.json` (đã gitignore), không bao giờ đè lên nhau.

---

### 2. Chuẩn bị trước khi cài

- **Git for Windows** (đã tích hợp sẵn **Git Credential Manager** để mở popup đăng nhập GitHub trên trình duyệt).
- Một tài khoản **GitHub** miễn phí.
- *(Tùy chọn)* **GitHub CLI (`gh`)** nếu bạn thích đăng nhập qua terminal (`gh auth login`).

---

### 3. Thiết lập Máy 1 (máy chính, ví dụ `work-pc`)

1. **Tạo kho Private trên GitHub:**
   - Truy cập GitHub → **New repository** → đặt tên ví dụ `TaskDock-Data`.
   - Chọn **Private** (bắt buộc).
   - **Không** tick thêm README / `.gitignore` / License để kho trống sạch cho lần đẩy đầu tiên.
   - Chép URL dạng HTTPS: `https://github.com/<your-username>/TaskDock-Data.git`.

2. **Gắn URL vào TaskDock:**
   - Mở TaskDock (`Ctrl+Alt+T` hoặc bấm vào thanh Pill góc dưới bên trái) → mở **Cửa sổ chính** → chọn tab **Cài đặt (Settings)**.
   - Tại **Thư mục Private Hub cục bộ**, chọn thư mục riêng nằm *ngoài* thư mục mã nguồn (ví dụ: `C:\Users\<ban>\TaskDock-Data`).
   - Đặt **Vai trò máy (Machine role)** là `work-pc` và tên máy dễ nhận biết.
   - Dán URL `https://github.com/<your-username>/TaskDock-Data.git` vào ô **Private GitHub Repo URL**.
   - Bấm **Lưu thay đổi (Save changes)**.

3. **Đẩy dữ liệu lần đầu:**
   - Bấm nút **Đồng bộ ngay (Sync now)** trên thanh tiêu đề cửa sổ chính.
   - Nếu là lần đầu đăng nhập GitHub trên máy, cửa sổ trình duyệt của Windows Git Credential Manager sẽ hiện ra để bạn xác nhận tài khoản.
   - Quan sát **Sync Toast** báo `SYNCED` và dải kiểm tra 3 bước trong Cài đặt (`1. Kho cục bộ` · `2. GitHub Remote` · `3. Đồng bộ sẵn sàng`) đều chuyển xanh.
   - *(Lưu ý kỹ thuật: ở lần push đầu tiên lên kho trống, TaskDock tự động gắn nhánh upstream bằng `git push -u origin <branch>`.)*

4. **Lấy Mã đồng bộ `TD1:...` cho Máy 2:**
   - Trong **Cài đặt** → thẻ **Mã đồng bộ cho máy khác (`TD1:...`)**, bấm **Chép mã đồng bộ**.
   - **Lưu ý bảo mật:** Mã `TD1:...` chỉ mã hóa Base64-URL cho `{ remoteUrl, branch, suggestedRole }` — **KHÔNG chứa mật khẩu, PAT hay token nào**. Bạn có thể yên tâm gửi chuỗi `TD1:...` này sang Máy 2 qua ghi chú hoặc tin nhắn cá nhân.

---

### 4. Thiết lập Máy 2 (laptop / máy cá nhân, ví dụ `personal-pc`)

1. **Cài đặt TaskDock:**
   - Tải bản **Windows Installer** (`TaskDock_0.3.0_x64-setup.exe` — cài per-user, không cần quyền Admin) hoặc giải nén bản **Portable ZIP** (`TaskDock-v0.3.0-win-x64-portable.zip`) từ trang GitHub Releases.
2. **Mở bảng Clone 1-click:**
   - Mở TaskDock → Cửa sổ chính → **Cài đặt** → mở rộng mục **Nối máy này vào Private Hub có sẵn (Clone 1-click)**.
3. **Dán mã `TD1:...`:**
   - Dán mã `TD1:...` (hoặc URL repo Private) vào ô nhập. TaskDock tự phân tích và hiển thị xem trước URL repo + nhánh + vai trò gợi ý.
4. **Chọn thư mục & vai trò máy:**
   - Nhập đường dẫn thư mục trống hoặc thư mục mới cho Private Hub trên Máy 2 (ví dụ: `C:\Users\<ban>\TaskDock-Data`).
   - Chọn vai trò `personal-pc` (hoặc `work-pc` nếu là máy công ty thứ 2) và đặt tên máy.
   - Bấm **Clone & Kết nối**.
5. **Đăng nhập GitHub qua popup Windows:**
   - Cửa sổ **Git Credential Manager** sẽ bật lên để bạn đăng nhập tài khoản GitHub (hỗ trợ 2FA/Passkey).
   - Ngay sau khi đăng nhập xong, TaskDock tự động:
     - Clone Private Hub về thư mục đã chọn,
     - Bật `.githooks` nếu kho có sẵn hook bảo vệ,
     - Tạo khung `local-vars.json` cục bộ (gitignored, không ghi đè nếu đã có),
     - Nhập toàn bộ cluster, đầu việc, lịch tự động và nhật ký vào SQLite cục bộ.

> **Nếu bạn bấm nhầm Hủy ở popup đăng nhập hoặc máy bị chặn popup:**
> Form nhập trên TaskDock vẫn giữ nguyên dữ liệu để bạn không phải gõ lại. Mở PowerShell, chạy `gh auth login` (hoặc `git ls-remote https://github.com/<your-username>/TaskDock-Data.git`) một lần để Windows lưu phiên đăng nhập GitHub, sau đó bấm lại **Clone & Kết nối**.

---

### 5. Biến cục bộ `local-vars.json` và phân quyền máy `allowed_hosts`

#### `local-vars.json` (KHÔNG đồng bộ lên GitHub)
Mỗi máy lưu cấu hình đường dẫn riêng trong `<PrivateHub>\local-vars.json` (nằm trong `.gitignore`):

```json
{
  "machine_role": "personal-pc",
  "machine_name": "MY-LAPTOP",
  "vars": {
    "PYTHON_EXE": "C:\\Python312\\python.exe",
    "BACKUP_DIR": "C:\\Users\\you\\Backups"
  }
}
```

- Khi một lịch tự động (G1) dùng biến dạng `${PYTHON_EXE}` hoặc `${BACKUP_DIR}` mà máy hiện tại chưa khai báo trong `local-vars.json`, dải trạng thái trong **Cài đặt** sẽ cảnh báo rõ tên biến còn thiếu thay vì chạy lỗi âm thầm.

#### `allowed_hosts` (`work-pc` / `personal-pc` / `all`)
Mỗi lịch tự động đều gắn thẻ `allowed_hosts`:
- `work-pc`: chỉ chạy nền trên máy có `machine_role = "work-pc"`. Trên `personal-pc`, bạn vẫn xem được lịch và lịch sử chạy ở chế độ chỉ đọc (read-only).
- `personal-pc`: chỉ chạy nền trên máy cá nhân.
- `all`: chạy trên mọi máy đã kết nối Private Hub.

---

### 6. Cơ chế tự động đồng bộ & xử lý xung đột an toàn (`BLOCKED_CONFLICT`)

| Cơ chế | Hành vi |
|---|---|
| **Tự động kéo (Auto-pull)** | Chạy lúc khởi động ứng dụng và **mỗi 10 phút** chạy nền (bỏ qua nếu đang có thay đổi cục bộ chưa đẩy hoặc chưa gắn remote `origin`). |
| **Tự động đẩy (Auto-push)** | Gom thay đổi và đẩy tự động sau **120 giây** kể từ lần sửa cuối; ngoài ra luôn có nút **Đồng bộ ngay** kèm Sync Toast trên thanh tiêu đề. |
| **Trộn dữ liệu (LWW Merge)** | Trộn theo mốc sửa mới nhất (`updated_at_utc` + `updated_by_host`); xóa việc lan truyền an toàn qua dấu xóa mềm (`deleted_at_utc`). |
| **Chặn rò rỉ & lực ép** | Tự quét khóa bí mật trước khi commit (`BLOCKED_SECRET`), kiểm tra hook (`BLOCKED_HOOK`) và **không bao giờ** chạy `git push --force`. |

#### Khi gặp `BLOCKED_CONFLICT`
Nếu hai máy cùng chỉnh đúng một file JSON trong lúc mất mạng và Git không thể tự trộn:
1. TaskDock lập tức chạy `git rebase --abort` để đưa kho về trạng thái nguyên vẹn (**0 mất dữ liệu**) và hiển thị trạng thái `BLOCKED_CONFLICT`.
2. Cách xử lý nhanh trong PowerShell:
   ```powershell
   cd C:\Users\<ban>\TaskDock-Data
   git status
   git pull --rebase origin main
   # Nếu Git báo file xung đột: mở file JSON, giữ phần đúng, rồi chạy:
   git add <file-da-sua>
   git rebase --continue
   ```
3. Quay lại TaskDock và bấm **Đồng bộ ngay** — trạng thái sẽ trở về `SYNCED`.

---

<a id="english"></a>
## English

### 1. Why a GitHub Private Repository? (2-Hub Architecture)

TaskDock strictly separates **public application source code** (`TaskDock`) from **your personal tasks and schedules** (your own **GitHub Private Repository**, e.g. `TaskDock-Data`):

- **100% Free & Server-less:** Unlimited private repos on GitHub with no paid sync server to host or maintain.
- **Offline-First:** Every UI and CLI read/write hits your local **SQLite WAL** database immediately; Git sync catches up cleanly whenever you are online.
- **Auditable & Fail-Closed:** Full Git history, built-in secret scanning before commit, `.gitattributes` LF line-ending enforcement, and zero `git push --force`.
- **Clean Per-Machine Isolation:** Machine-specific paths live in gitignored `local-vars.json`, so your work workstation and personal laptop never overwrite each other's tool paths.

---

### 2. Prerequisites

- **Git for Windows** (includes **Git Credential Manager** for browser-based GitHub sign-in).
- A free **GitHub** account.
- *(Optional)* **GitHub CLI (`gh`)** if you prefer authenticating via `gh auth login`.

---

### 3. Machine 1 Setup (Primary PC, e.g. `work-pc`)

1. **Create an empty Private repository on GitHub:**
   - Go to GitHub → **New repository** → name it e.g. `TaskDock-Data`.
   - Select **Private**.
   - Leave it completely empty (do not initialize with README / `.gitignore` / License).
   - Copy the HTTPS URL: `https://github.com/<your-username>/TaskDock-Data.git`.

2. **Configure TaskDock Settings:**
   - Open TaskDock (`Ctrl+Alt+T` or click the bottom-left taskbar Pill) → **Main Window** → **Settings**.
   - Set **Private Hub directory** to a folder *outside* the `TaskDock` source code repo (for example, `C:\Users\<you>\TaskDock-Data`).
   - Set **Machine role** to `work-pc` and enter a recognizable **Machine name**.
   - Paste `https://github.com/<your-username>/TaskDock-Data.git` into **Private GitHub Repo URL**.
   - Click **Save changes**.

3. **Run your first sync:**
   - Click **Sync now** in the Main Window header.
   - Sign in if the Windows Git Credential Manager popup appears.
   - Confirm the Sync Status Toast reports `SYNCED` and all 3 steps on the **Sync Readiness Strip** (`1. Local Hub` · `2. GitHub Remote` · `3. Ready to Sync`) turn green.
   - *(On an empty remote repository, TaskDock automatically skips rebase and runs `git push -u origin <branch>`.)*

4. **Copy your `TD1:...` Sync Join Code:**
   - In **Settings** → **Sync Join Code (`TD1:...`)**, click **Copy join code**.
   - **Security note:** `TD1:...` only Base64-URL encodes `{ remoteUrl, branch, suggestedRole }`. It contains **ZERO passwords, PATs, or tokens** (and TaskDock actively rejects embedded credentials), making it safe to transfer to your second PC.

---

### 4. Machine 2 Setup (Laptop / Second PC, e.g. `personal-pc`)

1. **Install TaskDock:**
   - Download the **Windows Installer** (`TaskDock_0.3.0_x64-setup.exe` — per-user install, no Admin/UAC prompt) or extract the **Portable ZIP** (`TaskDock-v0.3.0-win-x64-portable.zip`) from GitHub Releases.
2. **Open 1-Click Clone & Connect:**
   - Launch TaskDock → **Main Window** → **Settings** → expand **Connect to an existing Private Hub (1-Click Clone)**.
3. **Paste your `TD1:...` code:**
   - Paste the `TD1:...` Join Code (or private repo URL). TaskDock previews the repository URL, branch, and suggested role automatically.
4. **Pick a local folder & machine role:**
   - Choose a new or empty target folder (e.g. `C:\Users\<you>\TaskDock-Data`), set role to `personal-pc` and enter a machine name, then click **Clone & Connect**.
5. **Sign in via Windows GitHub popup:**
   - Authenticate when the **Git Credential Manager** prompt appears.
   - TaskDock clones your Private Hub, enables `.githooks` (if present), creates a fresh gitignored `local-vars.json` skeleton, and imports all clusters, tasks, schedules, and run history into your local SQLite database.

> **Authentication tip:** If you accidentally close the GitHub login popup, TaskDock preserves all form inputs and shows recovery steps. Run `gh auth login` (or `git ls-remote https://github.com/<your-username>/TaskDock-Data.git`) once in PowerShell to cache your GitHub credentials, then click **Clone & Connect** again.

---

### 5. Machine Variables (`local-vars.json`) & Host Scoping (`allowed_hosts`)

#### `local-vars.json` (Gitignored — Never Pushed)
Each PC maintains its own local executable and directory paths in `<PrivateHub>\local-vars.json`:

```json
{
  "machine_role": "personal-pc",
  "machine_name": "MY-LAPTOP",
  "vars": {
    "PYTHON_EXE": "C:\\Python312\\python.exe",
    "BACKUP_DIR": "C:\\Users\\you\\Backups"
  }
}
```

- If an enabled `G1` local automation job references a `${VAR}` placeholder that is missing on the current PC, the **Settings Readiness Strip** highlights the missing variable name clearly instead of failing silently.

#### `allowed_hosts` (`work-pc` / `personal-pc` / `all`)
- `work-pc`: executes only on machines configured with `machine_role = "work-pc"`; visible read-only (with synced history) on `personal-pc`.
- `personal-pc`: executes only on personal machines.
- `all`: eligible to run on every connected machine.

---

### 6. Automatic Sync Cadence & Safe Conflict Recovery (`BLOCKED_CONFLICT`)

| Mechanism | Behavior |
|---|---|
| **Auto-pull** | Runs on app startup and every **10 minutes** in the background (skipped while local unpushed edits are queued or when no `origin` remote is configured). |
| **Auto-push** | Debounced **120 seconds** after local edits, plus an on-demand **Sync now** button in the header with live Sync Status Toast feedback. |
| **LWW Merge** | Deterministic Last-Write-Wins merge (`updated_at_utc` + `updated_by_host`) with soft-delete tombstones (`deleted_at_utc`). |
| **Fail-Closed Guards** | Scans staged blobs for secrets (`BLOCKED_SECRET`), honors repo hooks (`BLOCKED_HOOK`), and never runs `git push --force`. |

#### Recovering from `BLOCKED_CONFLICT`
If two machines modify the exact same JSON file while offline and Git cannot auto-merge during rebase:
1. TaskDock automatically runs `git rebase --abort` to leave your repository intact with **zero data loss**, and surfaces `BLOCKED_CONFLICT`.
2. Resolve cleanly in PowerShell:
   ```powershell
   cd C:\Users\<you>\TaskDock-Data
   git status
   git pull --rebase origin main
   # Resolve any conflict markers in the reported JSON file, then:
   git add <resolved-file>
   git rebase --continue
   ```
3. Return to TaskDock and click **Sync now** to confirm `SYNCED`.
