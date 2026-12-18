# RustMail 0.9.1 alpha trên Windows

Đối chiếu với Nimbra desktop 0.1.68 trong Documents/github/desktop, dựa trên docs/guide.md, docs/keys.md, Cargo.toml và mã nguồn phần giao diện, trình soạn, thao tác và nhận dạng mã. Nimbra dùng thêm nimbra-core 0.1.87. Bảng dưới đây nhóm theo luồng sử dụng, chưa phải kiểm kê từng lệnh nội bộ.

## 0.9.1 — chức năng mới

- **More → Add or remove label** trên thư đang mở để tạo và gắn nhãn. **Actions → Local labels** để lọc hoặc xóa nhãn. Nhãn thuộc bản cài này, gắn theo tài khoản, thư mục và ID thư. Di chuyển thư có thể làm mất liên kết với nhãn. Xóa nhãn không xóa thư.
- **Actions → Group conversations** để gom thư cùng mã hội thoại trong một tài khoản và thư mục. Chọn dòng có mũi tên để bung nhóm. Back thu lại. Dùng khung đọc rộng để xem các dòng cạnh nội dung. Thư thiếu mã chuỗi vẫn đứng riêng. Khi thu gọn, thao tác chọn nhiều chỉ áp dụng cho các dòng đang hiện.
- **Actions → Customize shortcuts** đổi 11 phím chữ cái bằng cách chọn thao tác rồi chọn phím. Nếu phím đã dùng, hai thao tác đổi phím cho nhau. Chọn Restore default keys để đặt lại. Phím X dành cho chọn thư. Các tổ hợp Ctrl và phím hệ thống cố định. Danh sách bên dưới và trợ giúp hiển thị phím mặc định, menu Actions phản ánh tùy chỉnh.
- **Actions → Download history** chọn tài khoản và một thư mục hiện tại hoặc sáu thư mục chuẩn. Tùy chọn tải tiêu đề hoặc kèm nội dung. Chọn Stop history download để dừng sau yêu cầu hiện tại. Chọn tải lại để làm mới danh sách cũ. Tiến độ lưu theo thư mục, không có tác vụ tự chạy lại khi thoát. Giới hạn 100.000 thư mỗi thư mục. Cấu trúc thư mục, quyền máy chủ và thay đổi trong lúc phân trang có thể ảnh hưởng kết quả. Chỉ tìm kiếm tiêu đề, người gửi và siêu dữ liệu. Việc đồng bộ thường xuyên chỉ cập nhật phần gần nhất. Thư bị xóa ở thiết bị khác có thể còn trong lịch sử cũ.
- Bản sao lịch sử dùng DPAPI với tệp history-*.bin trong thư mục dữ liệu. Không lưu kèm tệp đính kèm trong bản sao lịch sử. IMAP và JMAP có thể phải tải nguyên thư qua mạng để trích nội dung. Thư quá lớn hoặc không đọc được sẽ được bỏ qua. Số lượng lớn có thể tốn RAM, thời gian và dung lượng. Tắt bản sao ngoại tuyến trong Actions để dọn cả lịch sử.
- **Add account → IMAP / JMAP → JMAP** dùng URL phiên HTTPS và token Bearer. Bản thử nghiệm yêu cầu cùng giao thức, máy chủ và cổng cho phiên, API và tải tệp, chặn chuyển hướng. Dùng tài khoản mail chính của phiên. Gửi cần identity khớp địa chỉ và quyền submission. Hộp thư được kiểm tra khoảng 30 giây một lần, chưa có push JMAP.
- Ảnh PNG/JPEG theo Content-ID được vẽ trong thư HTML bằng Direct2D. Giới hạn 6 MiB mỗi ảnh, 4096 px mỗi chiều, khoảng 4 triệu điểm ảnh mỗi ảnh và 6 triệu tổng cộng. EWS chỉ xét 12 mục đầu và tối đa 10 MiB. Ảnh tải ngoài bị chặn. Chưa có GIF, SVG hoặc ảnh dạng data URL.

## Bắt đầu

- Bấm **Actions** hoặc **Ctrl+K** để đổi sáng/tối, bật khung đọc, chọn tài khoản gửi mặc định và quản lý bản sao ngoại tuyến. Khung đọc bên cạnh danh sách cần cửa sổ rộng ít nhất 1240 đơn vị ở tỷ lệ 100%. Thu hẹp cửa sổ sẽ chuyển sang đọc toàn khung.
- Bấm **Settings** để quản lý tài khoản, chữ ký và thông báo. Xóa tài khoản cũng xóa nháp và thư chờ gửi cục bộ của tài khoản đó. Kiểm tra Outbox trước.
- Giữ **Ctrl** và bấm từng thư, hoặc **Ctrl+A** khi danh sách có tiêu điểm. Bấm **Selected** để gắn sao, đổi trạng thái đã đọc hoặc di chuyển. Thao tác máy chủ tối đa 100 thư mỗi lần, có thể thành công một phần.
- Mở thư rồi bấm **More** để xem các thao tác bổ sung. Kẹp giấy dưới ngày gửi cho phép lưu tệp với tên mới. Không tự mở tệp.
- Trong **Compose**, dùng **Ctrl+B/I/U** để định dạng, **Ctrl+S** để lưu nháp, **Ctrl+Enter** để xác nhận gửi. **Outbox** chứa nháp trên máy này và thư hẹn giờ. **Drafts** là thư mục trên máy chủ.

## Gửi và dữ liệu

**Send** chờ 10 giây sau khi xác nhận. Dùng **Ctrl+Z** ở hộp thư để lấy lại thư vừa xếp hàng trước khi bắt đầu gửi. **Send later** có các mốc 10 phút, 1 giờ, 3 giờ, 24 giờ, 2 ngày và 1 tuần. Đóng ứng dụng không hủy lịch. Khi mở lại, thư quá hạn có thể được gửi ngay. Nếu mất kết nối hoặc ứng dụng thoát khi đang gửi, kiểm tra Sent trước khi gửi lại từ Outbox để tránh gửi hai lần.

Trong %LOCALAPPDATA%\RustMail, accounts.bin lưu tài khoản, library.bin lưu tùy chọn, dấu sao và bộ nhớ ngoại tuyến, outbox.bin lưu nháp và hàng đợi. Windows DPAPI gắn dữ liệu với người dùng Windows. Tắt bản sao ngoại tuyến không xóa Outbox. Nháp có thể tham chiếu tệp trên máy hoặc tệp gốc Exchange. Giữ các tệp này cho đến khi gửi xong.

## So sánh theo nhóm

| Nhóm | RustMail hiện có | Phần còn thiếu hoặc giới hạn |
|---|---|---|
| Tài khoản | Hộp thư hợp nhất, thông báo theo tài khoản, Gmail bằng mật khẩu ứng dụng, Microsoft qua device code, IMAP thủ công, Exchange nội bộ qua EWS | JMAP thử nghiệm. Chưa có tự phát hiện đầy đủ hay đăng nhập Google OAuth. Microsoft cần client ID riêng |
| Nhận thư | IMAP IDLE và EWS streaming, kiểm tra định kỳ khi lỗi | Phụ thuộc máy chủ và ứng dụng đang chạy. Chưa có đầy đủ nút trên thông báo và huy hiệu chưa đọc |
| Ngoại tuyến | Tối đa 200 tiêu đề mỗi thư mục mỗi tài khoản và 40 bản văn bản thư đã mở đủ nhỏ | Tải lịch sử tùy chọn như trên. Chưa tự phát lại mọi thao tác khi có mạng |
| Đọc | Win32, litehtml, Direct2D, DirectWrite, chế độ văn bản, thu phóng HTML, tìm thư liên quan, nhận dạng mã xác minh theo yêu cầu | Có hội thoại thu gọn trong thư mục và ảnh CID PNG/JPEG. Chưa có ảnh ngoài, in, xem trước mọi loại tệp hay toàn bộ CSS |
| Phân loại | Filters, nhóm Gmail theo máy chủ, tệp đính kèm, sao, nhắc việc, tạm ẩn, chặn theo tài khoản | Sao, chặn, nhắc và tạm ẩn lưu cục bộ theo tài khoản. Chưa đồng bộ nhãn tùy ý, hẹn theo lịch hoặc chỉ nhắc khi chưa có trả lời |
| Tìm kiếm | Lọc thư đã tải theo người gửi, chủ đề, tài khoản, ngày UTC, trạng thái và đính kèm | Chưa tìm toàn văn trên toàn máy chủ. Thư liên quan giới hạn trong dữ liệu đã tải |
| Quản lý | Đọc/chưa đọc, chuyển thư mục, lưu trữ, rác và thao tác nhiều thư | Máy chủ phải hỗ trợ thao tác và thư mục đích. Chưa hoàn tác mọi thao tác |
| Soạn | To/Cc/Bcc, gợi ý từ thư, chữ ký, trả lời tất cả, chuyển tiếp, đính kèm, kéo thả, đậm/nghiêng/gạch chân | Chưa có đầy đủ danh sách định dạng, ảnh nội dòng, nhiều chữ ký và bí danh |
| Nháp và gửi | Tự lưu nháp sau khi ngừng nhập, gửi sau, hủy trong thời gian chờ | Nháp cục bộ chưa đồng bộ giữa thiết bị. Chưa có lịch tùy ngày giờ |
| Giao diện | Sáng/tối, khung đọc thích ứng, menu lệnh, phím tắt | Chưa kéo đổi độ rộng tùy ý, tìm lệnh bằng gõ chữ, đổi mọi tổ hợp phím, đa ngôn ngữ hay thu phóng toàn ứng dụng |
| Hệ thống | Bộ cài Windows và cập nhật tại máy khi chạy build.ps1 | Chưa đăng ký ứng dụng email mặc định, cập nhật trực tuyến, macOS, Linux hoặc tích hợp trợ lý MCP |

## Phím tắt và tìm kiếm

Bấm **?** tại hộp thư để xem trợ giúp. Dùng **/** để tìm, **J/K** để di chuyển, **R/A/F** để trả lời, trả lời tất cả hoặc chuyển tiếp, **S** gắn sao, **U** đổi trạng thái đọc, **H** tạm ẩn, **E** lưu trữ, **V** di chuyển, **Ctrl+1…9** đổi chế độ xem tài khoản. Dùng **Ctrl + / −** và **Ctrl+0** khi đọc HTML.

- `from:alex subject:"weekly report" -is:read`
- `account:work has:attachment after:2026-01-01`
- `is:starred before:2027-01-01`

## Kiểm chứng

Kiểm thử tự động dùng dữ liệu giả và cửa sổ ẩn. Chưa kiểm thử đợt này với hộp thư thật, máy chủ công ty, tệp đính kèm thật hoặc việc gửi thư qua mạng. Mô-đun nhận dạng mã xác minh phỏng theo src/codes.rs của Nimbra, có bản quyền và giấy phép MIT trong THIRD-PARTY.txt. Không dùng WebView2 hay Tauri.

## Thông báo Windows

Dùng Setup để đăng ký định danh RustMail.Desktop trong shortcut Start. Mở Settings, chọn tài khoản, bật Notifications on rồi lưu. Chọn Test notification để gửi thử một thông báo Windows không chứa dữ liệu thư. Thử nghiệm này độc lập với việc bật báo thư của từng tài khoản. Dùng Win+N trên Windows 11 để xem trung tâm thông báo. Nếu không thấy banner, kiểm tra Settings → System → Notifications → RustMail và Do not disturb của Windows.

Giữ ứng dụng chạy hoặc thu nhỏ. Lần đầu tải hộp thư trống dữ liệu cục bộ chỉ tạo mốc so sánh. Mỗi lần làm mới có thư mới chưa đọc sẽ báo theo tài khoản, không đưa nội dung hoặc chủ đề ra màn hình. Hiện chưa mở thư bằng cách bấm thông báo. Khi Windows không cung cấp được API toast, ứng dụng thử dùng thông báo khay hệ thống cho thư mới. Nếu Windows tắt thông báo, ứng dụng tôn trọng trạng thái này.
