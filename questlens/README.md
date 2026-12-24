## QuestLens 0.4.1 • Steam

Mở **Steam** ở thanh bên hoặc bấm phải biểu tượng QuestLens trong khay. Không cần cài SteamConnec riêng. Nếu bản cũ tự chạy, bỏ chọn Mở cùng Windows trong SteamConnec rồi thoát từ khay. Mỗi lần mở mục Steam, ứng dụng kiểm tra DNS (kèm IP phân giải thực tế và file hosts), TCP 443, HTTPS, CDN, Community và trang đăng nhập. Các phép đo gửi truy vấn tới các DNS công cộng và lưu tối đa 100 lần trong SQLite cục bộ. Tùy chọn kiểm tra khi mở Steam vẫn hoạt động dưới khay (chỉ để đo, không tự sửa DNS).

Nếu DNS thay thế truy cập được Store (có thể bấm vào dòng DNS đạt HTTP 200 để chọn), bấm **Sửa và mở Store trong Steam** rồi xác nhận trực tiếp trên giao diện và UAC. Ứng dụng ưu tiên áp dụng quy tắc Windows (NRPT) cho `.steampowered.com` và `.steamcommunity.com`; nếu DNS nhà mạng (IPv4/IPv6) vẫn ghi đè, ứng dụng tự dự phòng sang đặt DNS IPv4/IPv6 cho card mạng đang dùng (có sao lưu cấu hình gốc) và tự làm mới `steamwebhelper.exe` để Steam mở Store ngay. Chọn **Khôi phục DNS** để gỡ quy tắc và trả card mạng về cấu hình DNS ban đầu bất cứ lúc nào. Lỗi -101 có thể vẫn xảy ra nếu nhà mạng chặn ở lớp DPI/SNI. Không tắt xác thực TLS. Dùng chung cập nhật QuestLens.

# QuestLens 0.4.1 • Windows x64

Giải nén cả thư mục, đóng bản Tay Cầm Việt chạy riêng và mở QuestLens.exe. Cần WebView2 Runtime. Giữ WebView2Loader.dll cạnh EXE nếu có. Khi đóng Hub bằng X hoặc thu vào khay, bộ nhận tay cầm và phím tắt vẫn chạy. Để dừng hẳn, nhấp phải biểu tượng khay và chọn Thoát QuestLens.

## Tay Cầm Việt

- Mở trang **Tay Cầm Việt → Thiết bị**, chọn tay cầm và nhấn nút. Quét lại nếu cần. Với XInput, game nhận trực tiếp. Ánh xạ đầu ra Xbox chỉ áp dụng cho đường giả lập ViGEm, cần có trình điều khiển tương thích.
- Mở **Hồ sơ → Tạo bản sao**, đổi tên, chỉnh vùng chết và ánh xạ, nhấn **Lưu và áp dụng** trước khi thoát trang. Dùng chung %APPDATA%/TayCamViet/cau-hinh.json với bản cũ. Khi thử nghiệm nên sao lưu tệp này trước.
- **Kiểm tra → Bắt đầu đo lại** để đếm lần bấm, nhả và theo dõi biên độ analog. **Nhật ký** hiển thị các sự kiện kết nối.
- **HidHide** dùng trình điều khiển và cấu hình chung của Windows. Kiểm tra đúng ứng dụng được phép trước khi ẩn thiết bị. Không cần thay đổi HidHide để dùng phím tắt.
- Không chạy trình cập nhật cũ vì gói của nó dành riêng cho TayCamViet.exe. Bản khôi phục kiểm tra cập nhật từ Zinit-mid/QuestLens. Khi thử nghiệm, không bấm cài 0.3.2 nếu cần giữ bản đang phát triển.

## Chụp và xem ảnh

| Bàn phím | Tay cầm mặc định | Tác vụ |
|---|---|---|
| Alt + Q | LB + RB + Back | Chụp vùng góc dưới trái, rộng 32%, cao 54% hoặc vùng đã lưu |
| Alt + S | Chưa gán | Kéo chuột chọn vùng trên màn hình chính. Esc hoặc chuột phải để hủy |
| Alt + H | LB + RB + Start | Bật/tắt khung xem trước |
| Esc | | Đóng khung đang được focus |

Dùng Cài đặt để đổi tổ hợp trên tay cầm đang chọn. Phím vật lý được nhận trước bước ánh xạ. Có thể kiểm tra xung đột Alt trong Cài đặt. Dùng game dạng cửa sổ không viền trên màn hình chính chưa xoay. Hub tự ẩn khi chụp. Kéo tiêu đề để di chuyển khung xem. Ảnh gần nhất nằm trong RAM cho đến khi chụp tiếp hoặc thoát hẳn. Đọc chữ dùng Windows OCR. Tìm bằng ảnh có thể gửi ảnh tới hãng AI đã chọn. Kiểm tra vùng ảnh và quyền tính phí trước khi dùng.

## Kiến trúc

- src/main.tsx hiển thị Hub, màn hình chọn vùng, OCR, cập nhật và khung xem ảnh. src/Controller.tsx quản lý tay cầm.
- src/AiSettings.tsx quản lý nhà cung cấp, khóa dự phòng và giới hạn sử dụng. src/vision.ts chuẩn bị ảnh, định dạng yêu cầu, đọc phản hồi và quản lý bộ nhớ đệm.
- src/Guide.tsx gửi ảnh và kết quả qua IPC, nhận diện địa điểm và lọc video. src/mobile.ts và src/mobile.html là mã nguồn trang điện thoại. build-ui.cjs nhúng mã đã biên dịch vào dist/mobile.html để Rust đọc lúc build.
- npm run dev khởi động Vite cho PC. Khi sửa trang điện thoại, chạy lại npm run build rồi biên dịch Rust để nhúng trang mới.
- src-tauri/src/main.rs đăng ký lệnh Tauri và khay hệ thống. lens.rs và crates/questlens-core xử lý DXGI, tổ hợp phím và lưu vùng chụp.
- ai.rs quản lý khóa phiên, DPAPI và thời gian chờ sau lỗi 402 hoặc 429. Giao diện chọn thứ tự hãng và hạn mức. Không đưa khóa thật vào repo. Kho cũ khác định dạng có thể cần nhập lại khóa. Hãy giữ bản sao cấu hình trước khi thử nghiệm.
- phone.rs phục vụ dist/mobile.html qua HTTP trên IPv4 nội bộ, cổng 41783. Chỉ dùng mạng tin cậy. Thiết bị cùng mạng truy cập được địa chỉ PC có thể xem ảnh khi web đang bật. Chọn Dừng chia sẻ để thu hồi đường dẫn.
- system.rs chạy OCR, mở Lens và kiểm tra cập nhật. Các tệp PowerShell nằm trong src-tauri/scripts. Khóa và dữ liệu AI được truyền qua stdin.

## Kiểm tra và đóng gói

Clone toàn bộ kho QuestLens. Cài Rust stable MSVC, Visual Studio Build Tools C++, Windows SDK, WebView2 Runtime và Node 22 trở lên. Chạy trong thư mục questlens.

~~~powershell
npm ci
npm run build
cargo test --locked --workspace --features questlens/custom-protocol
cargo build --locked --release --workspace --features questlens/custom-protocol
.\target\release\QuestLens.exe
~~~

Giữ WebView2Loader.dll cạnh QuestLens.exe nếu có. Đây là ứng dụng độc lập. Không cần app cũ, tệp ZIP, tools/bridge.py hay trình khởi chạy ngoài.

Kiểm thử giao diện sau khi build bằng `npx playwright install chromium` và `npm run test:ui`. Đặt CHROME_BIN nếu dùng Chromium có sẵn. Các bài thử mô phỏng IPC và HTTP, không gọi dịch vụ AI thật.

Trước khi phát hành cần thử game trên máy thật, DPI, tay cầm, OCR, DPAPI, điện thoại cùng mạng, API có khóa và quá trình khởi động lại sau cập nhật.
