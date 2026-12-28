# QuestLens • Hướng dẫn sử dụng

Ứng dụng nhận cập nhật tự động từ [GitHub Releases](https://github.com/Zinit-mid/QuestLens/releases/latest).

## Chụp màn hình & gửi thẳng điện thoại / iPad

Mặc định QuestLens bật **chế độ gửi thẳng sang điện thoại / iPad** để không hiện khung đè lên game sau khi chụp:

- **Alt + Q**: Chụp nhanh vùng nhiệm vụ (mặc định góc dưới trái).
- **Alt + T**: Chụp nhanh vùng phụ đề (mặc định giữa dưới) và dịch thẳng sang tiếng Việt.
- **Alt + S**: Khoanh vùng tự do trên màn hình game (có thể lưu vùng mới cho `Alt + Q` hoặc `Alt + T`).
- **Alt + H**: Ẩn hoặc hiện khung Overlay trên PC bất cứ lúc nào.

Cả 4 lệnh trên đều có thể gán tổ hợp nút trên tay cầm tại **Cài đặt → Phím tắt và tay cầm**.

## Kết nối điện thoại / iPad

1. Mở QuestLens trên PC: trang web nội bộ tự động khởi động và hiển thị **mã QR** ngay ở màn hình chính.
2. Quét mã QR hoặc mở đường dẫn trên Chrome/Safari cùng mạng Wi-Fi với PC. Nếu dùng Wi-Fi công cộng, bật tùy chọn **Khóa bằng mã riêng** để chỉ thiết bị có mã mới truy cập được.
3. Trên điện thoại/iPad, bạn có thể:
   - Xem **lịch sử 10 ảnh gần nhất** mà không bị mất câu trả lời cũ khi chụp ảnh mới.
   - Bấm **Chụp PC**, **Chụp & Dịch**, **Phân tích ảnh (AI)**, **Dịch ảnh này** hoặc gõ câu hỏi nối tiếp trực tiếp trên điện thoại ngay cả khi đã thu QuestLens vào khay.
   - Mở nhanh tìm kiếm YouTube, Google hoặc Wiki theo đúng tên game đang chơi mà không cần khóa API.
4. **Dừng chia sẻ** hoặc **Thoát QuestLens** ở khay hệ thống sẽ tắt ngay máy chủ nội bộ.

## Tìm video

Nếu ảnh chỉ có tên Everfrost và biểu tượng rương, hãy chụp bản đồ lớn có tên địa điểm gần rương hoặc sửa từ khóa trên điện thoại. Kết quả khớp theo tên chưa xác nhận được đường vào đúng rương.

Danh mục cục bộ dùng các mốc trong [video của Mastah Gaming](https://www.youtube.com/watch?v=TeKNT7zTB8g). Để tìm thêm video, mở **Tìm trên YouTube** trên PC và nhập khóa YouTube Data API v3. Khóa này chỉ giữ trong phiên. Tìm trực tuyến gửi từ khóa đến Google và sử dụng hạn mức của khóa.

## Đối chiếu địa hình với bản đồ lớn

Trong mục **Phân tích hình ảnh bằng AI**, chọn **Giữ ảnh để so với lần chụp sau**. Bấm **Quay lại**, mở bản đồ trong game rồi nhấn Alt + S chụp thêm vùng có nhân vật, mốc địa hình và tên khu vực. Giữ cửa sổ xem trước, tránh bấm Đóng vì ảnh bổ sung nằm trong bộ nhớ của cửa sổ.

## Chọn AI và kiểm soát chi phí

1. Mở **Cài đặt → Trợ lý AI**, chọn nhà cung cấp. Bấm **Lấy API key** ngay dưới ô nhập để mở trang chính thức trong trình duyệt mặc định. Đăng nhập, tạo khóa, dán vào QuestLens rồi bấm **Lưu trên máy** để dùng lại sau khi khởi động. Nếu dùng máy chung, chọn **Giữ khóa trong phiên** rồi thoát hẳn từ biểu tượng khay khi dùng xong. Chọn **Xóa** cạnh từng khóa để bỏ khóa ngay. Khóa không gửi đến điện thoại.
2. Sau khi chụp, mở **Hướng dẫn → Phân tích hình ảnh bằng AI**. Kiểm tra ảnh, từ khóa và nội dung OCR. Các dịch vụ có thể tính phí cần được cho phép trước khi gửi. Nếu chỉ muốn tìm video thủ công, bấm Chia sẻ mà không nhập khóa.
3. Bấm **Gửi ảnh** để gọi hãng đã chọn. Bấm Chia sẻ sau khi có kết quả nếu muốn đọc hướng dẫn đó trên điện thoại. Khi gặp lỗi hạn mức 402 hoặc 429, QuestLens có thể thử khóa kế tiếp và hãng dự phòng đã chọn.

| Lựa chọn | Cách sử dụng |
| --- | --- |
| [OpenRouter](https://openrouter.ai/openrouter/free) | Mặc định dùng openrouter/free. Cần khóa và mô hình miễn phí đọc ảnh còn khả dụng. OpenRouter chuyển yêu cầu đến nhà cung cấp mô hình. |
| [Ollama](https://docs.ollama.com/api/openai-compatibility) | Dùng mô hình ảnh đã cài trên PC, mặc định qwen3-vl:8b. Không cần khóa. |
| [Groq](https://console.groq.com/docs/vision) | Chọn Groq nếu đã có khóa, kiểm tra hạn mức tài khoản. |
| [Gemini](https://aistudio.google.com/docs/google-search) | Bật Google Search nếu cần tra web. Tùy chọn này mặc định tắt. |
| [OpenAI](https://developers.openai.com/api/docs/models/gpt-4.1-mini), [Claude](https://platform.claude.com/docs/en/build-with-claude/vision), [Mistral](https://docs.mistral.ai/inference/conversations/vision) | Chọn mô hình nhận ảnh và dùng khóa API tương ứng. |

Các hãng ngoài Gemini chỉ phân tích ảnh và văn bản. Câu trả lời có thể sai. Đối chiếu video, địa danh và hướng trên bản đồ trước khi di chuyển.

### Quản lý khóa trên Windows

- **Lưu trên máy** áp dụng cho các khóa vừa nhập. QuestLens mã hóa bằng Windows DPAPI theo tài khoản Windows hiện tại. Bản lưu nằm trong thư mục `%LOCALAPPDATA%\vn.zinit.questlens\keys`. Các ứng dụng chạy bằng cùng tài khoản Windows có thể giải mã nếu đọc được tệp. Không chia sẻ tài khoản hoặc thư mục này.
- **Lưu máy** cạnh khóa đang dùng sẽ giữ riêng khóa đó cho lần sau. **Chỉ phiên** bỏ bản lưu trên máy, dùng tiếp trong RAM đến khi thoát hẳn. **Xóa** bỏ khóa trong QuestLens kể cả bản lưu. Nếu cần thu hồi khóa tại nhà cung cấp, hãy mở trang quản lý API của hãng.
- Tắt cửa sổ có thể chỉ thu ứng dụng vào khay. Để kiểm tra, chọn **Thoát QuestLens** ở khay, mở lại và kiểm tra các dòng **Đã lưu trên máy**. Thao tác này không gọi AI.
- Trong **Hãng dự phòng**, số khóa sẵn sàng chỉ tính khóa đã nhập và không trong thời gian chờ. Ứng dụng không gọi API để kiểm tra số dư.

### Dùng nhiều khóa và nhiều hãng

1. Tại **Cài đặt → Trợ lý AI**, chọn một hãng. Dán khóa đầu tiên, bấm **+ Thêm khóa** cho mỗi khóa bổ sung rồi chọn **Lưu trên máy** hoặc **Giữ khóa trong phiên**. Lặp lại với từng hãng muốn sử dụng. Không nhập lại các khóa đang có trong danh sách.
2. Chọn lại hãng chính. Bấm **Ưu tiên** ở khóa muốn thử trước. Khi một khóa thành công, ứng dụng ưu tiên khóa đó cho lần sau trong cùng hãng.
3. Mở **Hãng dự phòng** của hãng chính, thêm từng hãng theo thứ tự muốn thử. Ví dụ, nếu Groq là hãng chính thì thêm OpenRouter rồi Google Gemini. Bấm **↑ Lên** để đổi thứ tự. Danh sách dự phòng được lưu riêng cho từng hãng chính. Không thêm hãng nào nếu không muốn gửi ảnh sang dịch vụ khác.
4. Khi gửi, kiểm tra danh sách dự phòng và bật **Cho phép dự phòng có thể tính phí** nếu cần. Nếu bỏ chọn, dịch vụ dự phòng có thể tính phí sẽ được bỏ qua. Mỗi hãng nhận cùng ảnh, câu hỏi và OCR khi đến lượt. Google Search chỉ dùng khi đã bật cho Gemini. Khóa không chuyển giữa các hãng.
5. Khi gặp 402 hoặc 429, khóa tạm nghỉ theo thời gian máy chủ yêu cầu, mặc định 60 giây. Các khóa cùng tài khoản có thể chung hạn mức. Mỗi khóa chỉ thử tối đa một lần cho một yêu cầu. Lỗi mạng, sai khóa và lỗi quyền truy cập sẽ dừng. Mỗi lần thử tính một lượt, kể cả 402 và 429. Hai lỗi này được hoàn lại phần dự trù tiền trong ứng dụng.

### Giới hạn và lưu kết quả

- Mặc định 20 lần gửi và 10.000 đồng dự trù mỗi ngày theo giờ máy, tính chung các hãng. Chỉnh trong **Ngân sách, nén ảnh và lưu kết quả**. Đặt ngân sách 0 đồng để chỉ dùng cấu hình OpenRouter miễn phí hoặc Ollama mặc định. Đặt 0 lượt để chặn mọi lần gọi mới.
- Trước khi gọi dịch vụ có phí, ứng dụng kiểm tra số tiền dự trù từng lượt. Nếu có số token phù hợp cho mô hình mặc định, ứng dụng ước tính lại theo đơn giá tham khảo và tỷ giá giả định 26.000 đồng/USD. Với mô hình tùy chỉnh, tra web, lỗi sau khi gửi hoặc thiếu số liệu, ứng dụng giữ mức dự trù. Hãy chỉnh mức này theo giá của hãng. Giới hạn trong ứng dụng không đảm bảo hóa đơn thực tế. Hãy thiết lập thêm hạn mức tại nhà cung cấp nếu có.
- Nén ảnh áp dụng cho bản gửi AI, cạnh dài tối đa 1280 px hoặc 2048 px nếu tắt chế độ nén. Chọn vùng nhỏ khi chữ khó đọc.
- QuestLens lưu trên PC tối đa 30 câu trả lời cùng mã băm, chỉ dùng lại trong 7 ngày khi ảnh, câu hỏi, OCR và cấu hình khớp. Kết quả có thể chứa thông tin từ ảnh. Dùng **Xóa kết quả lưu** hoặc tắt lưu để xóa dữ liệu này. Dùng lại kết quả không tốn lượt.

