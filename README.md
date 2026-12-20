# QuestLens

Trợ lý chơi game trên Windows x64. [Hướng dẫn sử dụng](questlens/HUONG-DAN.md).

## Mã nguồn

Bản gốc Rust và React [0.2.0](questlens/README.md) từ [TayCamViet](https://github.com/Zinit-mid/TayCamViet/commit/4726ef17213920c82c88427bdc93ca0c51a3d8ff) kèm các thành phần tay cầm cần thiết. Chạy các lệnh build trong thư mục questlens. Kết quả build từ mã nguồn này thiếu những tính năng thêm sau 0.2.0. Không dùng để thay thế bản đang phát hành.

## Bản Windows 0.3.2

[Tải QuestLens 0.3.2](https://raw.githubusercontent.com/Zinit-mid/QuestLens/main/questlens/QuestLens-0.3.2-Windows-x64.zip). Người dùng 0.3.1 chọn **Kiểm tra cập nhật** để chuyển sang kho này. Giữ kênh cũ tại TayCamViet cho các bản chưa chuyển.

- [Giao diện máy tính và điện thoại](recovered) trích từ bản phát hành 0.3.1. JavaScript đã đóng gói. Chưa khôi phục được toàn bộ Rust và TypeScript gốc của 0.3.1.
- [Công cụ chuyển kênh](tools/bridge.py) dùng gói 0.3.1 đã xác minh, cập nhật phiên bản và địa chỉ nguồn. Tại thư mục gốc chạy `python tools/bridge.py --extract` với Node.js 24 và Python 3. Đối chiếu SHA-256 trong [update.json](questlens/update.json) trước khi phát hành.
- GitHub Actions chỉ kiểm tra mã nguồn nền 0.2.0. Không tự ghi đè gói phát hành.
