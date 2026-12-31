# Hướng dẫn AI Nội bộ (Tách việc thông minh) & Local Agent API / Local AI Smart Intake & Local Agent API Guide

> [Tiếng Việt](#tieng-viet) · [English](#english)
>
> **Phiên bản:** `v0.3.0` · **Phạm vi:** 100% chuẩn OpenAI-compatible (`/v1`) tự lưu trữ (Local / LAN / Private Gateway) & REST JSON API nội bộ trên `127.0.0.1`.

---

<a id="tieng-viet"></a>
## Tiếng Việt

### 1. Tách việc thông minh (Smart Task Intake) hoạt động thế nào?

**Tách việc AI (Smart Task Intake)** giúp bạn biến email dài, chuỗi chat Teams/Slack, biên bản họp hoặc **ảnh chụp màn hình** thành danh sách đầu việc có cấu trúc ngay trong TaskDock — hoàn toàn trên hạ tầng AI nội bộ của tổ chức:

1. **Đầu vào đa phương thức (Chữ + Ảnh Vision):**
   - Bấm nút **Tách việc AI** trên thanh công cụ tab **Việc cần làm** hoặc trên thanh tiêu đề **Popover** (`Ctrl+Alt+T`).
   - Dán văn bản (email, tin nhắn, ghi chú họp) và/hoặc bấm **`Ctrl+V`** để dán trực tiếp ảnh chụp màn hình (hoặc chọn tối đa **3 ảnh**).
   - Ảnh được **tự động thu gọn phía trình duyệt (client-side Canvas)** xuống bề ngang tối đa **`<= 1280px`** (JPEG chất lượng `0.85`, tổng payload tối đa `10 MB`) trước khi gửi lên máy chủ AI nội bộ có hỗ trợ Vision.
2. **Bảng duyệt đề xuất G2 (Human-in-the-Loop):**
   - AI **không bao giờ tự ý ghi thẳng vào cơ sở dữ liệu**. Mọi kết quả chỉ là bản nháp `ProposedTask[]` đã đối chiếu với:
     - Danh mục **Cụm dự án (Clusters)** hiện có (hoặc gợi ý tạo cụm mới khi cần),
     - Mốc ngày giờ theo múi giờ **`Asia/Ho_Chi_Minh`** (UTC+7),
     - Danh sách đầu việc đang mở (tối đa 40 việc) để **cảnh báo trùng lặp** — các dòng nghi trùng được **tự động bỏ tick** để tránh tạo việc lặp ngoài ý muốn.
   - Bạn chỉnh trực tiếp tiêu đề, cụm, độ ưu tiên, hạn chót (`due_date`), chọn ghim **Làm hôm nay (`focus_date`)**, rồi bấm **Lưu N việc đã chọn** (hỗ trợ **Hoàn tác / Undo** đầy đủ).
3. **Giữ nguyên nguyên tắc Zero-LLM cho lịch chạy nền:**
   - Mọi lịch định kỳ chạy nền vẫn tuân thủ tuyệt đối **Zero-LLM** (chỉ các script cục bộ tất định `G1` được tự động chạy; tác vụ `G2` không bao giờ tự gọi LLM).
   - AI nội bộ chỉ chạy khi bạn chủ động bấm **Tách việc AI**, chạy `taskdock-cli intake`, hoặc gọi `POST /v1/ai/intake` (cũng chỉ trả nháp, không tự lưu).

---

### 2. Mô hình Bảo mật & An toàn NDA nhiều lớp

| Lớp bảo vệ | Cơ chế thực thi trong lõi Rust (`taskdock-core`) |
|---|---|
| **1. Chặn Cloud AI công cộng (`private_ai_only`)** | Mặc định **BẬT (`true`)**. Từ chối cứng mọi kết nối tới các tên miền AI Cloud công cộng (`api.openai.com`, `api.anthropic.com`, `generativelanguage.googleapis.com`, `api.deepseek.com`, `openrouter.ai`, `api.groq.com`, `api.mistral.ai`, `api.together.xyz`, `api.x.ai`, `api.cohere.com`, `bedrock-runtime.*.amazonaws.com`, `*.openai.azure.com`). Chỉ cho phép mạng LAN/loopback và gateway nội bộ do quản trị viên cấu hình. |
| **2. Ưu tiên LAN → dự phòng WAN** | Thử kết nối `lan_base_url` trước với thời gian chờ nhanh (`2.5s` connect timeout). Nếu bạn làm việc từ xa/WFH ngoài mạng văn phòng, tự động chuyển sang `wan_base_url` kèm các header tùy chỉnh (ví dụ `ngrok-skip-browser-warning: 1`). |
| **3. Tự động che bí mật phía máy khách (`[REDACTED_SECRET]`)** | Trước khi gửi nội dung đi, lõi Rust tự quét và thay thế khóa PEM, khóa API (OpenAI/Anthropic/GitHub/Google/AWS/Slack), cặp `password=` / `secret=` / `api_key=` / `token=`, và chuỗi kết nối CSDL (`postgres://`, `mysql://`, `mongodb://`, `mssql://`, `Server=...;Password=...`) bằng `[REDACTED_SECRET]`, đồng thời báo rõ số lượng đã che trên bảng xem trước. |
| **4. Lưu API Key mã hóa Windows DPAPI** | API Key cá nhân được mã hóa theo tài khoản Windows hiện tại qua Win32 `CryptProtectData` (`CRYPTPROTECT_UI_FORBIDDEN`) tại `%LOCALAPPDATA%\TaskDock\ai-secret.dpapi`. **Không bao giờ** ghi vào `app-config.json`, **không bao giờ** đồng bộ lên Git / Private Hub, và không hiển thị lại dạng chữ rõ trên giao diện. |
| **5. Chế độ 1 máy — Không cần tài khoản GitHub** | Đồng nghiệp dùng trên 1 máy có thể chạy hoàn toàn cục bộ với **SQLite WAL + AI nội bộ** ngay sau khi cài — **không bắt buộc** tạo tài khoản GitHub hay cấu hình Private Hub. Đồng bộ GitHub Private Repo hoàn toàn là tùy chọn cho người dùng từ 2 máy trở lên. |

---

### 3. Triển khai cho nhóm (Team Onboarding: Sidecar `ai-profile.json` hoặc Mã `TDAI1:...`)

Quản trị viên hệ thống có thể phân phối cấu hình endpoint AI nội bộ cho đồng nghiệp bằng **1 trong 2 cách không chứa bí mật**:

#### Cách A — Tệp sidecar `ai-profile.json` đặt cạnh `TaskDock.exe`
Chép tệp `ai-profile.json` vào cùng thư mục với `TaskDock.exe` (hoặc `%LOCALAPPDATA%\TaskDock\ai-profile.json`). Khi mở TaskDock lần đầu, ứng dụng tự nạp cấu hình endpoint nếu người dùng chưa tự tùy chỉnh.

```json
{
  "profile_name": "Company Local AI (32K Vision)",
  "lan_base_url": "http://192.168.1.10:8443/v1",
  "wan_base_url": "https://ai-gateway.example.com/v1",
  "model": "local-vision-model",
  "custom_headers": {
    "ngrok-skip-browser-warning": "1"
  },
  "private_ai_only": true,
  "timeout_secs": 45
}
```

> **An toàn bắt buộc:** Không đặt `api_key` hay header `Authorization` / `X-API-Key` trong `ai-profile.json`. Nếu lỡ có mặt, TaskDock sẽ chủ động loại bỏ và không bao giờ sử dụng.

#### Cách B — Mã cấu hình không chứa khóa `TDAI1:...`
- Trên máy đã cấu hình mẫu, mở **Cài đặt → AI Nội bộ** → bấm **Chép mã `TDAI1:...`**.
- Gửi chuỗi `TDAI1:...` (JSON mã hóa Base64URL không padding, **từ chối tuyệt đối mọi credential nhúng**) cho đồng nghiệp.
- Đồng nghiệp dán vào ô **Mã cấu hình `TDAI1:...`** trong **Cài đặt → AI Nội bộ** rồi bấm áp dụng.

#### Hoàn tất trong 30 giây trên máy đồng nghiệp
1. Nhập **API Key cá nhân** (do quản trị viên AI nội bộ cấp riêng) vào ô **API Key (DPAPI)** → bấm **Lưu API Key**.
2. Bấm **Kiểm tra kết nối** (gọi `GET /ready` không cần key + `GET /v1/models` kèm Bearer key) → xác nhận trạng thái xanh `LAN` hoặc `WAN`, độ trễ (`ms`), tên model hợp lệ (nếu lỗi sẽ hiện mã `X-Request-ID` để tra soát).

---

### 4. Localhost Agent & AI-Master REST JSON API (`127.0.0.1`)

TaskDock tích hợp sẵn máy chủ HTTP/1.1 viết thuần Rust để các AI-master cục bộ (`Claude Code`, `Codex`, script Python/PowerShell, tác vụ tự động hóa trên cùng máy) đọc và cập nhật đầu việc an toàn kèm **cập nhật giao diện Pill/Popover tức thì (`< 50 ms`)** và lưu vết **Undo**.

#### Thông số kết nối & khám phá tự động
- **Địa chỉ mặc định:** `http://127.0.0.1:47821/v1` *(tự chuyển sang cổng trống `127.0.0.1:<port>` nếu cổng `47821` đang bận)*.
- **Tệp khám phá (Discovery file):** `%LOCALAPPDATA%\TaskDock\local-api.json`:
  ```json
  {
    "enabled": true,
    "base_url": "http://127.0.0.1:47821/v1",
    "port": 47821,
    "token": "<PER_MACHINE_HEX_TOKEN>",
    "pid": 12345,
    "version": "0.3.0"
  }
  ```
- Có thể bật/tắt bất cứ lúc nào trong **Cài đặt → Local Agent API** (`local_api_enabled`) hoặc bấm **Đổi Token mới** để xoay khóa tức thời.

#### Hàng rào bảo mật cứng
- **Chỉ lắng nghe `127.0.0.1`:** Không mở ra mạng LAN hay Internet.
- **Xác thực `Authorization: Bearer <token>`:** Kiểm tra constant-time trên mọi route `/v1/*` (ngoại trừ `GET /v1/health` tối giản trả `{ ok, version }`).
- **KHÔNG có header CORS (`Access-Control-Allow-Origin`):** Chặn hoàn toàn trang web/tab trình duyệt độc hại gọi sang localhost.
- **CẤM `DELETE` & CẤM `/run` shell:** Mọi yêu cầu `DELETE` hoặc đường dẫn chạy lệnh shell `/run` đều bị từ chối cứng (`403 Forbidden` / `405 Method Not Allowed`).
- **Giới hạn kích thước body:** Tối đa `12 MB` cho `/v1/ai/intake` và `1 MB` cho các endpoint còn lại. Mọi thao tác ghi đều tạo bản ghi **Undo** và gắn nhãn tùy chọn `source_agent`.

#### Danh sách Endpoint `/v1`

| Method & Path | Xác thực | Mô tả & Tham số chính |
|---|---|---|
| `GET /v1/health` | Không | Kiểm tra máy chủ đang chạy: `{ "ok": true, "version": "0.3.0" }`. |
| `GET /v1/summary` | Bearer | Bộ đếm (`overdue`, `due_today`, `focused_today`, `due_soon_7d`, `total_open`, `done_today`), ngày `today_vn`, danh sách cụm và các nhóm hàng đợi công việc. |
| `GET /v1/clusters` | Bearer | Liệt kê tất cả cụm dự án đang hoạt động. |
| `GET /v1/todos` | Bearer | Lọc danh sách việc: `?status=open\|done\|all`, `&cluster=<slug>`, `&bucket=urgent\|focused\|soon7d`. |
| `POST /v1/todos` | Bearer | Tạo đầu việc mới + Undo + tự làm mới UI. Body JSON: `title` *(bắt buộc)*, `cluster`, `priority` (`high\|normal\|low`), `due_date` (`YYYY-MM-DD`), `focus_date`, `notes`, `source_agent`. |
| `PATCH /v1/todos/:id` | Bearer | Cập nhật từng phần (`title`, `notes`, `priority`, `due_date`, `focus_date`, `status`, `source_agent`) kèm Undo. |
| `POST /v1/todos/:id/done` | Bearer | Đánh dấu hoàn thành đầu việc kèm Undo. |
| `POST /v1/todos/:id/focus` | Bearer | Ghim làm hôm nay (mặc định ngày VN hôm nay, hoặc `{ "date": "YYYY-MM-DD" }`, hoặc `{ "date": null }` / `{ "focus_date": null }` để bỏ ghim). |
| `POST /v1/todos/:id/defer` | Bearer | Dời hạn chót `due_date`: `{ "due_date": "YYYY-MM-DD" }` (kèm Undo). |
| `POST /v1/ai/intake` | Bearer | Gọi AI nội bộ trích xuất đề xuất từ `{ "text": "...", "hint": "...", "images": [...] }` — **chỉ trả bản nháp `IntakeResult`, không tự ghi vào DB**. |
| `POST /v1/sync` | Bearer | Chạy đồng bộ Git Private Hub theo cơ chế fail-closed và trả về `SyncReport`. |

#### Ví dụ gọi API sẵn sàng chạy (PowerShell / cURL / Python)

**PowerShell (tự đọc `local-api.json`):**
```powershell
$api = Get-Content "$env:LOCALAPPDATA\TaskDock\local-api.json" -Raw | ConvertFrom-Json
$headers = @{ Authorization = "Bearer $($api.token)" }

# 1) Kiểm tra sống (không cần token)
Invoke-RestMethod -Uri "$($api.base_url)/health"

# 2) Lấy tổng quan hàng đợi công việc
Invoke-RestMethod -Uri "$($api.base_url)/summary" -Headers $headers

# 3) Tạo đầu việc mới (Pill/Popover tự làm mới < 50ms)
$body = @{
    title        = "Rà soát biên bản kiểm thử tuần này"
    cluster      = "general"
    priority     = "high"
    due_date     = "2027-01-08"
    source_agent = "ai-master"
} | ConvertTo-Json
$created = Invoke-RestMethod -Method Post -Uri "$($api.base_url)/todos" `
    -Headers $headers -ContentType "application/json" -Body $body

# 4) Ghim làm hôm nay, dời hạn, hoặc đánh dấu xong (POST /v1/todos trả về { todo, undo })
Invoke-RestMethod -Method Post -Uri "$($api.base_url)/todos/$($created.todo.id)/focus" `
    -Headers $headers -ContentType "application/json" -Body '{}'
Invoke-RestMethod -Method Post -Uri "$($api.base_url)/todos/$($created.todo.id)/defer" `
    -Headers $headers -ContentType "application/json" -Body '{"due_date":"2027-01-10"}'
Invoke-RestMethod -Method Post -Uri "$($api.base_url)/todos/$($created.todo.id)/done" `
    -Headers $headers
```

**cURL (Git Bash / WSL / terminal):**
```bash
API_JSON="$LOCALAPPDATA/TaskDock/local-api.json"
BASE_URL=$(python -c "import json,os; print(json.load(open(os.path.expandvars(r'%LOCALAPPDATA%\TaskDock\local-api.json')))['base_url'])")
TOKEN=$(python -c "import json,os; print(json.load(open(os.path.expandvars(r'%LOCALAPPDATA%\TaskDock\local-api.json')))['token'])")

# Kiểm tra health & liệt kê việc gấp
curl -sS "$BASE_URL/health"
curl -sS "$BASE_URL/todos?status=open&bucket=urgent" \
  -H "Authorization: Bearer $TOKEN"

# Tạo việc & gọi AI intake (chỉ trả bản nháp, không tự ghi)
curl -sS -X POST "$BASE_URL/todos" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"title":"Chuẩn bị tài liệu phát hành","cluster":"general","priority":"normal","source_agent":"cli-script"}'

curl -sS -X POST "$BASE_URL/ai/intake" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"text":"Nhờ team cập nhật bảng thông số trước thứ Sáu tuần này.","images":[]}'
```

**Python (`urllib` chuẩn, không cần cài thêm thư viện):**
```python
import json, os, urllib.request

discovery = os.path.join(os.environ["LOCALAPPDATA"], "TaskDock", "local-api.json")
with open(discovery, "r", encoding="utf-8") as fh:
    api = json.load(fh)

BASE = api["base_url"]
HEADERS = {
    "Authorization": f"Bearer {api['token']}",
    "Content-Type": "application/json",
}

def call(method: str, path: str, payload: dict | None = None) -> dict:
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    req = urllib.request.Request(f"{BASE}{path}", data=data, headers=HEADERS, method=method)
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.loads(resp.read().decode("utf-8"))

summary = call("GET", "/summary")
print("Open tasks:", summary["counts"]["total_open"])

todo = call("POST", "/todos", {
    "title": "Xác minh kết quả kiểm thử tự động",
    "cluster": "general",
    "priority": "high",
    "due_date": "2027-01-09",
    "source_agent": "python-agent",
})
todo_id = todo["todo"]["id"]
call("PATCH", f"/todos/{todo_id}", {"notes": "Đã giao bổ sung log kiểm thử"})
call("POST", f"/todos/{todo_id}/focus", {})
```

---

### 5. Tra cứu nhanh `taskdock-cli` (Bản nâng cấp v0.3.0)

`taskdock-cli.exe` thao tác trực tiếp và an toàn qua SQLite WAL (hỗ trợ cờ toàn cục `--json`, `--db <path>`, `--data-dir <path>`):

```powershell
# Các lệnh quản lý hàng ngày
taskdock-cli list --json
taskdock-cli add "Kiểm tra danh mục phát hành" --cluster general --priority high --due 2027-01-10
taskdock-cli done "Kiểm tra danh mục"

# Lệnh mới trong v0.3.0 — Ghim làm hôm nay, dời hạn, tách việc AI & xem thông tin API
taskdock-cli focus "Kiểm tra danh mục"                     # Ghim làm hôm nay (ngày VN mặc định)
taskdock-cli focus <id-hoac-tien-to> --date 2027-01-08     # Ghim vào một ngày cụ thể
taskdock-cli unfocus <id-hoac-tien-to>                     # Bỏ ghim Làm hôm nay (giữ nguyên due_date)
taskdock-cli defer <id-hoac-tien-to> 2027-01-15            # Dời hạn chót due_date (có Undo)

# Gọi AI nội bộ từ terminal (trả đề xuất bản nháp, không tự ghi vào DB)
taskdock-cli intake --text "Gửi báo cáo tiến độ vào thứ Năm và cập nhật sơ đồ trước 10/01" --json
Get-Content .\notes.txt -Raw | taskdock-cli intake --stdin --json
taskdock-cli intake --text "Đọc đầu việc trong ảnh đính kèm" --image .\screenshot.png --json

# Xem địa chỉ & trạng thái Local Agent API (mặc định che token để tránh lộ màn hình)
taskdock-cli api-info
taskdock-cli api-info --show-token --json

# Quản lý cụm, lịch Zero-LLM và đồng bộ Private Hub
taskdock-cli clusters --json
taskdock-cli jobs --json
taskdock-cli run <job-slug>
taskdock-cli sync --json

# Khởi chạy MCP server thuần Rust (stdio JSON-RPC 2.0, không cần Python)
taskdock-cli mcp
taskdock-cli mcp --cluster my-project
```

---

### 6. MCP Server thuần Rust qua stdio (`taskdock-cli mcp` — v0.4.0)

`taskdock-cli.exe mcp` cung cấp máy chủ **Model Context Protocol (JSON-RPC 2.0 qua stdio)** viết hoàn toàn bằng Rust — đồng nghiệp và các trợ lý AI (Claude Code, Codex, Antigravity, v.v.) dùng trực tiếp không cần cài Python hay thư viện ngoài.

#### Hợp đồng 6 tool tương thích chuẩn

| Tool MCP | Tham số chính | Hành vi & Hàng rào an toàn |
|---|---|---|
| `taskdock_health` | *(không)* | Kiểm tra Local Agent API (`127.0.0.1`) hoặc chế độ SQLite dự phòng; **không bao giờ trả về hay ghi log Bearer token**. |
| `taskdock_today` | `cluster?` | Đếm `open` / `urgent` / `focused` / `global_open` / `global_overdue` và liệt kê việc đang mở (lọc theo cụm nếu có). |
| `taskdock_upsert` | `cluster`, `title`, `source_agent`, `priority?`, `due_date?`, `focus_today?`, `focus_date?`, `notes?`, `sync?` | **Chống trùng bắt buộc** (chuẩn hóa khoảng trắng & chữ hoa/thường trong cụm): đã có thì `PATCH`, chưa có thì `POST`, tự gắn `[via <source_agent>]` và Undo. |
| `taskdock_done` | `cluster`, `source_agent`, `todo_id?`, `title?`, `sync?` | Đánh dấu hoàn thành kèm Undo; **chặn cứng thao tác xuyên cụm** (chỉ đóng việc đang mở thuộc đúng `cluster`). |
| `taskdock_weekly_review` | `days=7`, `cluster?`, `include_markdown=true` | Tổng hợp việc đã hoàn thành trong `days` ngày qua và việc đang mở theo từng cụm, kèm khối Markdown sẵn sàng đối chiếu báo cáo tuần. |
| `taskdock_sync` | *(không)* | Kích hoạt đồng bộ Git Private Hub fail-closed (`POST /v1/sync`). |

#### Bảo mật & Tùy chọn khóa biên cụm
- **Chỉ kết nối loopback `127.0.0.1` / `localhost`** (đọc động `%LOCALAPPDATA%\TaskDock\local-api.json` ở mỗi lời gọi, vượt proxy doanh nghiệp bằng `no_proxy`, tự nhận token mới khi xoay khóa mà không cần khởi động lại MCP).
- **Không có tool `DELETE` và không có tool `/run` shell.**
- **Fail-open khi `TaskDock.exe` tắt:** Tự động dùng SQLite WAL dự phòng (giữ nguyên chống trùng, khóa biên cụm và Undo), hoặc trả về JSON có cấu trúc `{"status": "OFFLINE", ...}` khi tắt dự phòng (`--no-fallback-cli`).
- **Khóa biên cụm cấp máy chủ (tùy chọn):** Truyền `--cluster <slug>` (hoặc biến môi trường `TASKDOCK_MCP_CLUSTER`), hoặc `--cluster-config <path.json>` (`TASKDOCK_MCP_CLUSTER_CONFIG`) chứa `{"taskdock_cluster": "<slug>"}` để từ chối mọi thao tác ghi sang cụm khác.

#### Ví dụ cấu hình MCP chuẩn (JSON)

```json
{
  "mcpServers": {
    "taskdock": {
      "command": "C:\\Users\\<you>\\AppData\\Local\\Programs\\TaskDock\\taskdock-cli.exe",
      "args": ["mcp"]
    }
  }
}
```

---

<a id="english"></a>
## English

### 1. How Smart Task Intake Works

**Smart Task Intake** converts internal emails, chat threads, meeting notes, and **screenshots** into structured task proposals directly inside TaskDock using your organization's self-hosted OpenAI-compatible (`/v1`) AI gateway:

1. **Multimodal Input (Text + `Ctrl+V` Vision Screenshots):**
   - Open **Smart AI Intake** from the **Tasks** tab toolbar or the **Popover** header (`Ctrl+Alt+T`).
   - Paste raw text and/or press **`Ctrl+V`** to attach clipboard screenshots (or pick up to **3 images**).
   - Images are **automatically resized client-side** via HTML5 Canvas to max width **`<= 1280px`** (JPEG `0.85` quality, `<= 10 MB` total payload cap) before leaving the app.
2. **G2 Human-in-the-Loop Approval Table:**
   - The AI **never commits directly to SQLite**. It produces `ProposedTask[]` drafts matched against your existing **Clusters** (or suggesting a new cluster), anchored to `Asia/Ho_Chi_Minh` (`today_vn`), and checked against up to 40 open todos for **duplicate detection** (potential duplicates are **auto-unchecked** so duplicates never slip in).
   - Review or edit titles, clusters, priorities, due dates, notes, and **Focus today** toggles, then click **Save N selected tasks** (with full **Undo** support).
3. **Zero-LLM Background Scheduler Preserved:**
   - Recurring background jobs remain strictly **Zero-LLM** (`G1` deterministic local scripts only; `G2` tasks never auto-run).
   - Local AI runs strictly on demand when triggered from the UI, `taskdock-cli intake`, or draft-only `POST /v1/ai/intake`.

---

### 2. Privacy & NDA Security Model

| Safeguard | Enforcement in `taskdock-core` (Rust) |
|---|---|
| **1. Public-Cloud AI Blocklist (`private_ai_only`)** | Enabled by default (`true`). Hard-blocks public cloud AI hosts (`api.openai.com`, `api.anthropic.com`, `generativelanguage.googleapis.com`, `api.deepseek.com`, `openrouter.ai`, `api.groq.com`, `api.mistral.ai`, `api.together.xyz`, `api.x.ai`, `api.cohere.com`, `bedrock-runtime.*.amazonaws.com`, `*.openai.azure.com`). Allows RFC1918 LAN/loopback and admin-distributed private gateway URLs. |
| **2. LAN-First → WAN-Fallback** | Probes `lan_base_url` first with a fast `2.5s` connect timeout, automatically falling back to `wan_base_url` (with configured `custom_headers`, e.g. `ngrok-skip-browser-warning: 1`) when working off-site. |
| **3. Client-Side Secret Redactor (`[REDACTED_SECRET]`)** | Scrubs PEM private keys, OpenAI/Anthropic/GitHub/Google/AWS/Slack keys, `password=` / `secret=` / `api_key=` / `token=` pairs, and DB connection strings (`postgres://`, `mysql://`, `mongodb://`, `mssql://`, `Server=...;Password=...`) **before transmission**, surfacing the exact redaction count in the preview modal. |
| **4. Windows DPAPI Encrypted API Key** | Stored per-user via Win32 `CryptProtectData` (`CRYPTPROTECT_UI_FORBIDDEN`) at `%LOCALAPPDATA%\TaskDock\ai-secret.dpapi`. Never written to `app-config.json`, never synced to Git / Private Hub, never bundled into `ai-profile.json` or `TDAI1:...` codes, and never rendered back in plaintext. |
| **5. Zero-GitHub Local-Only Mode** | Single-PC colleagues do **not** need a GitHub account. TaskDock runs out-of-the-box with local SQLite WAL + Local AI; GitHub Private Hub sync remains optional for multi-PC users. |

---

### 3. Team Onboarding (`ai-profile.json` Sidecar or `TDAI1:...` Code)

Admins distribute non-secret endpoint profiles in two ways:

#### Option A — Sidecar `ai-profile.json` Next to `TaskDock.exe`
Place `ai-profile.json` alongside `TaskDock.exe` (or in `%LOCALAPPDATA%\TaskDock\ai-profile.json`). TaskDock auto-discovers it on startup when custom endpoints are not set, and strips any accidental `api_key`, `Authorization`, or `X-API-Key` fields.

```json
{
  "profile_name": "Company Local AI (32K Vision)",
  "lan_base_url": "http://192.168.1.10:8443/v1",
  "wan_base_url": "https://ai-gateway.example.com/v1",
  "model": "local-vision-model",
  "custom_headers": {
    "ngrok-skip-browser-warning": "1"
  },
  "private_ai_only": true,
  "timeout_secs": 45
}
```

#### Option B — Non-Secret `TDAI1:...` Profile Code
- Open **Settings → Local AI** on a configured PC and click **Copy `TDAI1:...` code** (URL-safe unpadded Base64 JSON; strictly rejects embedded credentials).
- Colleagues paste the code into **Settings → Local AI**, enter their personal API key once (DPAPI-encrypted), and click **Test Connection** (`GET /ready` + `GET /v1/models`, displaying `LAN`/`WAN`, latency, model check, and `X-Request-ID` on errors).

---

### 4. Localhost Agent & AI-Master REST JSON API (`127.0.0.1`)

TaskDock embeds a pure-Rust HTTP/1.1 API on `127.0.0.1` so local AI agents, AI-masters (`Claude Code`, `Codex`, scripts), and workflows can manage tasks safely with **live `< 50 ms` Pill/Popover UI refresh** and full **Undo** attribution.

#### Discovery & Security Boundary
- **Default Base URL:** `http://127.0.0.1:47821/v1` (falls back to an ephemeral loopback port if `47821` is busy).
- **Discovery file:** `%LOCALAPPDATA%\TaskDock\local-api.json` (`{ enabled, base_url, port, token, pid, version }`).
- **Hard security controls:**
  - Bound exclusively to loopback `127.0.0.1`.
  - Constant-time `Authorization: Bearer <token>` on every `/v1/*` route except minimal `GET /v1/health`.
  - **NO CORS headers** (`Access-Control-Allow-Origin` omitted so web pages cannot probe localhost).
  - **NO `DELETE` methods** and **NO shell `/run` endpoints** (hard-rejected with `403` / `405`).
  - Body size caps (`12 MB` on `/v1/ai/intake`, `1 MB` elsewhere); toggleable off and 1-click token rotation in Settings.

#### Endpoint Reference

| Method & Route | Auth | Description |
|---|---|---|
| `GET /v1/health` | None | Minimal liveness probe: `{ "ok": true, "version": "0.3.0" }`. |
| `GET /v1/summary` | Bearer | Dashboard counts, `today_vn`, clusters, and work-queue buckets. |
| `GET /v1/clusters` | Bearer | Active project clusters. |
| `GET /v1/todos` | Bearer | List/filter todos (`?status=open\|done\|all&cluster=<slug>&bucket=urgent\|focused\|soon7d`). |
| `POST /v1/todos` | Bearer | Create a todo with Undo + live UI refresh (`title`, `cluster`, `priority`, `due_date`, `focus_date`, `notes`, `source_agent`). |
| `PATCH /v1/todos/:id` | Bearer | Partial update (`title`, `notes`, `priority`, `due_date`, `focus_date`, `status`, `source_agent`) with Undo. |
| `POST /v1/todos/:id/done` | Bearer | Mark todo complete with Undo. |
| `POST /v1/todos/:id/focus` | Bearer | Pin to today (`{}`), pin to `{ "date": "YYYY-MM-DD" }`, or clear (`{ "date": null }` / `{ "focus_date": null }`). |
| `POST /v1/todos/:id/defer` | Bearer | Reschedule `due_date` (`{ "due_date": "YYYY-MM-DD" }`) with Undo. |
| `POST /v1/ai/intake` | Bearer | Run Local AI extraction and return draft `IntakeResult` proposals **without saving**. |
| `POST /v1/sync` | Bearer | Trigger fail-closed Private Hub Git sync and return `SyncReport`. |

#### Copy-Pasteable Examples (PowerShell / cURL / Python)

**PowerShell:**
```powershell
$api = Get-Content "$env:LOCALAPPDATA\TaskDock\local-api.json" -Raw | ConvertFrom-Json
$headers = @{ Authorization = "Bearer $($api.token)" }

Invoke-RestMethod -Uri "$($api.base_url)/health"
Invoke-RestMethod -Uri "$($api.base_url)/summary" -Headers $headers

$newTodo = @{
    title        = "Verify v0.3.0 release checksums"
    cluster      = "general"
    priority     = "high"
    due_date     = "2027-01-08"
    source_agent = "ai-master"
} | ConvertTo-Json
$todo = Invoke-RestMethod -Method Post -Uri "$($api.base_url)/todos" `
    -Headers $headers -ContentType "application/json" -Body $newTodo

Invoke-RestMethod -Method Post -Uri "$($api.base_url)/todos/$($todo.todo.id)/focus" `
    -Headers $headers -ContentType "application/json" -Body '{}'
Invoke-RestMethod -Method Post -Uri "$($api.base_url)/todos/$($todo.todo.id)/defer" `
    -Headers $headers -ContentType "application/json" -Body '{"due_date":"2027-01-10"}'
Invoke-RestMethod -Method Post -Uri "$($api.base_url)/todos/$($todo.todo.id)/done" `
    -Headers $headers
```

**cURL:**
```bash
BASE_URL=$(python -c "import json,os; print(json.load(open(os.path.expandvars(r'%LOCALAPPDATA%\TaskDock\local-api.json')))['base_url'])")
TOKEN=$(python -c "import json,os; print(json.load(open(os.path.expandvars(r'%LOCALAPPDATA%\TaskDock\local-api.json')))['token'])")

curl -sS "$BASE_URL/health"
curl -sS "$BASE_URL/todos?status=open&bucket=soon7d" -H "Authorization: Bearer $TOKEN"

curl -sS -X POST "$BASE_URL/todos" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"title":"Prepare sprint summary","cluster":"general","priority":"normal","source_agent":"agent-cli"}'

curl -sS -X POST "$BASE_URL/ai/intake" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"text":"Please finalize test report by Friday and review checklist tomorrow.","images":[]}'
```

**Python (stdlib only):**
```python
import json, os, urllib.request

discovery = os.path.join(os.environ["LOCALAPPDATA"], "TaskDock", "local-api.json")
with open(discovery, "r", encoding="utf-8") as fh:
    api = json.load(fh)

BASE = api["base_url"]
HEADERS = {
    "Authorization": f"Bearer {api['token']}",
    "Content-Type": "application/json",
}

def call(method: str, path: str, payload: dict | None = None) -> dict:
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    req = urllib.request.Request(f"{BASE}{path}", data=data, headers=HEADERS, method=method)
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.loads(resp.read().decode("utf-8"))

print("Summary:", call("GET", "/summary")["counts"])
created = call("POST", "/todos", {
    "title": "Run post-release smoke check",
    "cluster": "general",
    "priority": "high",
    "due_date": "2027-01-09",
    "source_agent": "python-master",
})
created_id = created["todo"]["id"]
call("PATCH", f"/todos/{created_id}", {"notes": "Linked to release checklist"})
call("POST", f"/todos/{created_id}/focus", {})
```

---

### 5. Upgraded `taskdock-cli` Reference (`v0.3.0`)

`taskdock-cli.exe` interacts directly with SQLite WAL (supports global flags `--json`, `--db <path>`, `--data-dir <path>`):

```powershell
# Everyday task operations
taskdock-cli list --json
taskdock-cli add "Review weekly checklist" --cluster general --priority high --due 2027-01-10
taskdock-cli done "Review weekly checklist"

# New in v0.3.0 — Focus, defer, Local AI intake, and Local API discovery
taskdock-cli focus "Review weekly checklist"               # Pin to today (Asia/Ho_Chi_Minh)
taskdock-cli focus <id-or-prefix> --date 2027-01-08        # Pin to a specific date
taskdock-cli unfocus <id-or-prefix>                        # Clear focus_date (keeps due_date)
taskdock-cli defer <id-or-prefix> 2027-01-15               # Reschedule due_date with Undo

# Draft-only Smart Task Intake via configured Local AI profile + DPAPI key
taskdock-cli intake --text "Send design review notes by Friday" --json
Get-Content .\meeting.txt -Raw | taskdock-cli intake --stdin --json
taskdock-cli intake --text "Extract tasks from screenshot" --image .\capture.png --json

# Inspect Local Agent API connection info (token masked by default)
taskdock-cli api-info
taskdock-cli api-info --show-token --json

# Clusters, Zero-LLM jobs, and Private Hub sync
taskdock-cli clusters --json
taskdock-cli jobs --json
taskdock-cli run <job-slug>
taskdock-cli sync --json

# Run the zero-dependency Rust MCP stdio server (JSON-RPC 2.0)
taskdock-cli mcp
taskdock-cli mcp --cluster my-project
```

---

### 6. Pure-Rust MCP Stdio Server (`taskdock-cli mcp` — v0.4.0)

`taskdock-cli.exe mcp` exposes a zero-Python **Model Context Protocol (JSON-RPC 2.0 over stdio)** server built directly into the shipped CLI binary for MCP-native AI clients (Claude Code, Codex, Antigravity, etc.).

#### Standard 6-Tool Contract

| MCP Tool | Key Parameters | Behavior & Safety Boundary |
|---|---|---|
| `taskdock_health` | *(none)* | Checks the loopback Local Agent API (`127.0.0.1`) and direct SQLite fallback availability; **never returns or logs the Bearer token**. |
| `taskdock_today` | `cluster?` | Returns `open`, `urgent`, `focused`, `global_open`, `global_overdue` counts and open items (optionally filtered by cluster). |
| `taskdock_upsert` | `cluster`, `title`, `source_agent`, `priority?`, `due_date?`, `focus_today?`, `focus_date?`, `notes?`, `sync?` | **Mandatory title deduplication** within `cluster` (case-insensitive, collapsed whitespace): updates existing open tasks via `PATCH` or creates via `POST` with `[via <source_agent>]` and Undo. |
| `taskdock_done` | `cluster`, `source_agent`, `todo_id?`, `title?`, `sync?` | Completes an open task with Undo; **strictly refuses cross-cluster modifications**. |
| `taskdock_weekly_review` | `days=7`, `cluster?`, `include_markdown=true` | Lists tasks completed in the last `days` days plus open tasks grouped by cluster, with an optional Markdown digest. |
| `taskdock_sync` | *(none)* | Triggers fail-closed Private Hub Git sync (`POST /v1/sync`). |

#### Security & Optional Server-Level Cluster Lock
- **Loopback-only (`127.0.0.1` / `localhost`):** Reads `%LOCALAPPDATA%\TaskDock\local-api.json` dynamically per request (`no_proxy`), picks up live token rotations automatically, and sanitizes tokens out of all error paths.
- **No `DELETE` and no shell `/run` tools.**
- **Fail-open when `TaskDock.exe` is closed:** Uses direct in-process SQLite WAL fallback (preserving deduplication, cluster boundaries, and Undo), or returns structured `{"status": "OFFLINE", ...}` when `--no-fallback-cli` is passed.
- **Optional cluster lock:** Pass `--cluster <slug>` (env `TASKDOCK_MCP_CLUSTER`) or `--cluster-config <path.json>` (env `TASKDOCK_MCP_CLUSTER_CONFIG`, reading `taskdock_cluster` or `cluster`) to lock writes to one cluster.

#### Generic MCP Client Configuration (JSON)

```json
{
  "mcpServers": {
    "taskdock": {
      "command": "C:\\Users\\<you>\\AppData\\Local\\Programs\\TaskDock\\taskdock-cli.exe",
      "args": ["mcp"]
    }
  }
}
```
