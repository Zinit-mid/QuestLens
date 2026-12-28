# QuestLens

Trợ lý chơi game trên Windows x64: chụp màn hình DXGI, dịch nhanh phụ đề, hỏi đáp AI trên điện thoại/iPad không đè lên game, quản lý tay cầm (Tay Cầm Việt + HidHide) và sửa lỗi kết nối Steam.

Xem [Hướng dẫn sử dụng chi tiết](questlens/HUONG-DAN.md) hoặc tải bản mới nhất tại [GitHub Releases](https://github.com/Zinit-mid/QuestLens/releases/latest).

## Tính năng chính (v0.5.3)

### 1. Trợ lý chơi game & màn hình phụ điện thoại / iPad
- **Đa game tự động**: Tự nhận diện tên cửa sổ game đang mở (hoặc nhập thủ công tên game ở trang chủ).
- **Phím tắt toàn cục & tay cầm**:
  - `Alt + Q`: Chụp nhanh vùng nhiệm vụ.
  - `Alt + T`: Chụp nhanh vùng phụ đề và dịch thẳng sang tiếng Việt.
  - `Alt + S`: Khoanh vùng tự do trên màn hình game (có thể ghim lại cho `Alt + Q` hoặc `Alt + T`).
  - `Alt + H`: Ẩn/hiện khung Overlay trên PC khi cần.
  - Cả 4 lệnh trên đều hỗ trợ gán tổ hợp nút trên tay cầm trong **Cài đặt → Phím tắt và tay cầm**.
- **Chế độ im lặng gửi thẳng điện thoại / iPad (mặc định bật)**:
  - Sau khi chụp (`Alt + Q` / `Alt + S` / `Alt + T`), ảnh được đẩy thẳng sang điện thoại/iPad qua mạng LAN mà không bật khung QuestLens đè lên game.
  - Quét mã QR tích hợp (không cần Internet) để mở trang đồng hành. Hỗ trợ **lịch sử 10 ảnh gần nhất**, phân tích ảnh, dịch tiếng Việt, chat hỏi tiếp AI, ghim vùng và mở nhanh YouTube / Google / Wiki (không cần API key).
  - Tùy chọn **Khóa bằng mã riêng** khi dùng trên Wi-Fi công cộng.
  - Gọi AI trực tiếp từ Rust (`reqwest`), tự động thu nhỏ ảnh 2K/4K trước khi gửi, và lưu khóa API bằng Win32 DPAPI trực tiếp không qua PowerShell.

### 2. Steam • Kiểm tra & sửa DNS nhanh
- Kiểm tra song song DNS, IP phân giải thực tế, file `hosts`, TCP 443, HTTPS, CDN, Community và trang đăng nhập.
- **Sửa và mở Store trong Steam**: Ưu tiên áp dụng quy tắc NRPT cho `.steampowered.com` và `.steamcommunity.com`, tự dự phòng sang đặt DNS IPv4/IPv6 cho card mạng (có sao lưu để **Khôi phục DNS** bất cứ lúc nào) và làm mới `steamwebhelper.exe` để vào Store trong vài giây.

### 3. Truy cập Web • Mở khóa web bị chặn (DoH + tách gói TLS)
- Mục riêng xử lý các trang web bị chặn DNS hoặc lỗi đặt lại kết nối `ERR_CONNECTION_RESET` (chặn SNI) bằng proxy cục bộ user-space (`127.0.0.1:41784`) kết hợp **DoH (Cloudflare 1.1.1.1 / Google 8.8.8.8)** và **tách gói TLS ClientHello**.
- Áp dụng theo danh sách tên miền qua Windows PAC (`AutoConfigURL`) — **không cài driver kernel**, an toàn cho anti-cheat game, không ảnh hưởng ping game và tự khôi phục sạch khi tắt hoặc thoát QuestLens.

### 4. Tay Cầm Việt & HidHide
- Quản lý hồ sơ, gán nút, kiểm tra tín hiệu analog/trigger/nút bấm theo thời gian thực.
- Tích hợp cài đặt & cấu hình **HidHide** với xác nhận trực tiếp trên giao diện.

## Phát triển & Build

```bash
cd questlens
npm ci
npm run build
npx playwright install chromium
npm run test:ui
```

Xem thêm [hướng dẫn biên dịch Windows](questlens/README.md) để build Rust/Tauri (`cargo test --locked --workspace --features questlens/custom-protocol` và `cargo build --locked --workspace --release --features questlens/custom-protocol`).
