# QuestLens

Trợ lý chơi game trên Windows x64. [Hướng dẫn sử dụng](questlens/HUONG-DAN.md).

## QuestLens 0.4.0 • Steam

Mở **Steam** ở thanh bên hoặc bấm phải biểu tượng QuestLens trong khay. Không cần cài SteamConnec riêng. Nếu bản cũ tự chạy, bỏ chọn Mở cùng Windows trong SteamConnec rồi thoát từ khay. Mỗi lần mở mục Steam, ứng dụng kiểm tra DNS, TCP 443, HTTPS, CDN, Community và trang đăng nhập. Các phép đo gửi truy vấn tới các DNS công cộng và lưu tối đa 100 lần trong SQLite cục bộ. Tùy chọn kiểm tra khi mở Steam vẫn hoạt động dưới khay. Bật tùy chọn này chỉ để đo, không tự sửa DNS.

Nếu DNS thay thế truy cập được Store, chọn sửa và xác nhận UAC để áp dụng quy tắc tạm cho store.steampowered.com trên Windows. Quy tắc ảnh hưởng ứng dụng dùng DNS Windows cho tên miền này. Chọn Khôi phục DNS để gỡ sớm hoặc nếu Windows tắt đột ngột trước khi hết 30 phút. Lỗi -101 có thể vẫn xảy ra khi DNS đã trả IP. Thử đối chiếu bằng điểm phát di động. Không tắt xác thực TLS. Dùng chung cập nhật QuestLens.

## Phát triển bản khôi phục 0.3.1

[Backend Rust](questlens/src-tauri/src) và [hướng dẫn build](questlens/README.md) dựa trên mã 0.2.0 từ [TayCamViet](https://github.com/Zinit-mid/TayCamViet/commit/4726ef17213920c82c88427bdc93ca0c51a3d8ff). Các lệnh xử lý AI, kho khóa, ảnh chụp, web điện thoại và cập nhật đã được viết lại theo giao diện 0.3.1. [Các script Windows](questlens/src-tauri/scripts) được khôi phục hoặc viết lại và nhúng lúc biên dịch.

[Giao diện TypeScript và React](questlens/src) được phục dựng từ mã TypeScript còn lưu và hành vi của bản 0.3.1, gồm cả bản sửa chia sẻ LAN trên iPad. Không có bản gốc để đối chiếu từng dòng. Bản build dùng mã nguồn trong questlens/src. Thư mục recovered chỉ lưu bản tham khảo cho công cụ chuyển kênh cũ.

Trong thư mục questlens, chạy `npm ci`, sau đó `npm run build`. Để chạy kiểm thử giao diện, dùng `npx playwright install chromium` và `npm run test:ui`. Xem [hướng dẫn biên dịch Windows](questlens/README.md) trước khi chạy Cargo. Gói kiểm thử không tự thay thế bản đang phát hành.

## Bản Windows 0.3.2

[Tải QuestLens 0.3.2](https://raw.githubusercontent.com/Zinit-mid/QuestLens/main/questlens/QuestLens-0.3.2-Windows-x64.zip). Người dùng 0.3.1 chọn **Kiểm tra cập nhật** để chuyển sang kho này. Giữ kênh cũ tại TayCamViet cho các bản chưa chuyển.

Công cụ lịch sử [bridge.py](tools/bridge.py) chỉ dùng để tái tạo gói chuyển kênh. Không cần chạy khi phát triển backend.
