# QuestLens

Trợ lý chơi game trên Windows x64. [Hướng dẫn sử dụng](questlens/HUONG-DAN.md).

## Phát triển bản khôi phục 0.3.1

[Backend Rust](questlens/src-tauri/src) và [hướng dẫn build](questlens/README.md) dựa trên mã 0.2.0 từ [TayCamViet](https://github.com/Zinit-mid/TayCamViet/commit/4726ef17213920c82c88427bdc93ca0c51a3d8ff). Các lệnh xử lý AI, kho khóa, ảnh chụp, web điện thoại và cập nhật đã được viết lại theo giao diện 0.3.1. [Các script Windows](questlens/src-tauri/scripts) được khôi phục hoặc viết lại và nhúng lúc biên dịch.

[Thư mục recovered](recovered) chứa JavaScript đã đóng gói, CSS và HTML lấy từ 0.3.1. Chưa có TypeScript gốc của giao diện mới. Có thể build ứng dụng từ repo mà không cần dùng tệp EXE hay ZIP phát hành. GitHub Actions kiểm thử và tạo gói thử nghiệm độc lập. Không dùng bản thử nghiệm để thay thế 0.3.2 đang phát hành.

## Bản Windows 0.3.2

[Tải QuestLens 0.3.2](https://raw.githubusercontent.com/Zinit-mid/QuestLens/main/questlens/QuestLens-0.3.2-Windows-x64.zip). Người dùng 0.3.1 chọn **Kiểm tra cập nhật** để chuyển sang kho này. Giữ kênh cũ tại TayCamViet cho các bản chưa chuyển.

Công cụ lịch sử [bridge.py](tools/bridge.py) chỉ dùng để tái tạo gói chuyển kênh. Không cần chạy khi phát triển backend.
