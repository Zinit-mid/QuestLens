# QuestLens 0.2.0 • Windows x64

Giải nén cả thư mục, đóng bản Tay Cầm Việt chạy riêng và mở QuestLens.exe. Cần WebView2 Runtime. Giữ WebView2Loader.dll cạnh EXE nếu có. Khi đóng Hub bằng X hoặc thu vào khay, bộ nhận tay cầm và phím tắt vẫn chạy. Để dừng hẳn, nhấp phải biểu tượng khay và chọn Thoát QuestLens.

## Tay Cầm Việt

- Mở trang **Tay Cầm Việt → Thiết bị**, chọn tay cầm và nhấn nút. Quét lại nếu cần. Với XInput, game nhận trực tiếp. Ánh xạ đầu ra Xbox chỉ áp dụng cho đường giả lập ViGEm, cần có trình điều khiển tương thích.
- Mở **Hồ sơ → Tạo bản sao**, đổi tên, chỉnh vùng chết và ánh xạ, nhấn **Lưu và áp dụng** trước khi thoát trang. Dùng chung %APPDATA%/TayCamViet/cau-hinh.json với bản cũ. Khi thử nghiệm nên sao lưu tệp này trước.
- **Kiểm tra → Bắt đầu đo lại** để đếm lần bấm, nhả và theo dõi biên độ analog. **Nhật ký** hiển thị các sự kiện kết nối.
- **HidHide** dùng trình điều khiển và cấu hình chung của Windows. Kiểm tra đúng ứng dụng được phép trước khi ẩn thiết bị. Không cần thay đổi HidHide để dùng phím tắt.
- Không chạy trình cập nhật cũ vì gói của nó dành riêng cho TayCamViet.exe. Chưa có trình cập nhật cho gói hợp nhất.

## Chụp và xem ảnh

| Bàn phím | Tay cầm mặc định | Tác vụ |
|---|---|---|
| Alt + Q | LB + RB + Back | Chụp vùng x = 65%, y = 10%, rộng 35%, cao 35% |
| Alt + S | Chưa gán | Kéo chuột chọn vùng trên màn hình chính. Esc hoặc chuột phải để hủy |
| Alt + H | LB + RB + Start | Bật/tắt khung xem trước |
| Esc | | Đóng khung đang được focus |

Dùng Cài đặt để đổi tổ hợp trên tay cầm đang chọn. Phím vật lý được nhận trước bước ánh xạ. Có thể kiểm tra xung đột Alt trong Cài đặt. Dùng game dạng cửa sổ không viền trên màn hình chính chưa xoay. Thu Hub trước khi chụp. Kéo tiêu đề để di chuyển khung xem. Ảnh gần nhất nằm trong RAM cho đến khi chụp tiếp hoặc thoát hẳn. Chưa có OCR, tra cứu hay gửi ảnh lên đám mây.

## Kiến trúc

- src/Controller.tsx hiển thị năm thẻ trong Hub. src/main.tsx hiển thị Hub, HUD và lớp chọn vùng.
- src-tauri/src/main.rs quản lý tray và lệnh. lens.rs đăng ký phím tắt, nhận cạnh nhấn và xếp lệnh qua kênh có giới hạn.
- crates/tay-cam-viet dùng lại các module Rust của thư mục src ở gốc kho. Không biên dịch cửa sổ eframe độc lập. src/engine.rs có callback tùy chọn chỉ nhận tay cầm đã chọn.
- crates/questlens-core xử lý vùng chọn theo tỉ lệ, chống lặp và chụp DXGI theo yêu cầu. Không giữ thiết bị D3D11 khi rảnh.

## Kiểm tra và đóng gói

Lấy cả nhánh questlens/hub, gồm vendor, assets và driver-package. Trong thư mục questlens với Rust MSVC, Windows SDK và Node 22, chạy lần lượt

~~~powershell
npm ci
npm run build
cargo test --locked --workspace
cargo build --locked --release --workspace --features questlens/custom-protocol
.\target\release\QuestLens.exe
~~~

Kiểm thử trình duyệt dùng mô phỏng IPC. Cài Playwright trong môi trường kiểm thử, cài Chromium bằng npx playwright install chromium, phục vụ dist qua HTTP cổng 5178 rồi chạy node tests/hub.cjs. Có thể đặt CHROME_BIN cho Chromium có sẵn.

Trước khi phát hành cần chạy trên Windows thật với USB, Bluetooth, nhiều tay cầm, ViGEm, HidHide, đóng/mở từ khay, đổi DPI và chụp khi game đang chạy. Xác nhận giữ tổ hợp chỉ tạo một lần chụp. Đo CPU, GPU và RAM khi rảnh.
