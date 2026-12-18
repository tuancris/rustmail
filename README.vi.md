<p align="center"><img src="packaging/icons/rustmail.png" width="96" alt="RustMail"></p>
<h1 align="center">RustMail</h1>
<p align="center">Ứng dụng email Windows viết bằng Rust và Win32 · 0.9.1 alpha · <a href="README.md">English</a></p>

## Cài đặt

Bộ cài Inno Setup có các bước Next, Install và Finish. Có thể tạo shortcut Desktop, mở ứng dụng từ Start hoặc gỡ trong Windows Settings. Dữ liệu tài khoản vẫn nằm ở %LOCALAPPDATA%\RustMail. Bản chạy trực tiếp dùng chung dữ liệu. Bản này chưa ký số. Khi phát triển, cài Inno Setup 6 và chạy .\build.ps1 để kiểm thử, đóng gói và nâng cấp bản đã cài trên máy này. Đóng RustMail trước khi nâng cấp. Script kiểm tra SHA-256 sau khi cập nhật. Dùng .\build.ps1 -PackageOnly nếu chỉ cần gói cài. Ứng dụng chưa tự tải bản phát hành qua Internet.

## Thêm tài khoản

- Gmail dùng địa chỉ đầy đủ và [mật khẩu ứng dụng](https://myaccount.google.com/apppasswords) riêng. Cần xác minh hai bước và chính sách cho phép. Không nhập mật khẩu Google chính.
- Microsoft 365 và Outlook.com dùng [device code](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code). Bản này chưa có client ID dùng chung. Trong Microsoft Entra, đăng ký ứng dụng public client cho loại tài khoản cần dùng, bật Allow public client flows, cấp quyền ủy nhiệm Exchange Online IMAP.AccessAsUser.All và SMTP.Send. Nhập Application (client) ID, không nhập secret. Mở https://microsoft.com/devicelogin và đăng nhập đúng địa chỉ đã điền. Tổ chức phải cho phép IMAP và SMTP AUTH. Khi refresh token hết hạn, ngắt rồi thêm lại.
- Exchange nội bộ dùng EWS, HTTPS 443, NTLM và /EWS/Exchange.asmx. Chỉ nhập tên máy chủ do IT xác nhận, không kèm https hay /owa. Nhập domain Windows và tên đăng nhập riêng hoặc để trống domain khi dùng UPN. Domain Windows có thể khác tên miền email. Không dùng mật khẩu thật cho máy chủ chưa xác minh. Nếu công ty chỉ bật ActiveSync, MAPI hoặc bắt buộc OAuth trên EWS, bản này chưa tương thích.

## Sử dụng
       
Chọn All mail hoặc Unread để lọc danh sách. Bấm vào thư để mở và nhấn Esc để quay lại.

Chọn + Account để thêm từng tài khoản. All accounts gộp các thư cùng thư mục theo thời gian. Kiểm tra From trước khi gửi thư mới. Reply dùng tài khoản nhận. Nút Alerts chuyển trạng thái của tài khoản đang chọn. Nút mắt ở ô mật khẩu Gmail và Exchange cho phép xem tạm mật khẩu. Khi chuyển ứng dụng, mật khẩu sẽ tự che lại. Thu nhỏ ứng dụng để tiếp tục nhận thông báo. Đóng cửa sổ sẽ dừng ứng dụng. Thông báo hiện địa chỉ tài khoản. Windows có thể ẩn thông báo trong chế độ tập trung.

Gmail và Microsoft dùng IMAP IDLE. Exchange đăng ký [EWS Streaming Notifications](https://learn.microsoft.com/en-us/exchange/client-developer/exchange-web-services/how-to-stream-notifications-about-mailbox-events-by-using-ews-in-exchange). Nếu luồng lỗi, ứng dụng chờ 30 giây rồi kiểm tra lại. Không đảm bảo nhận tức thì. Nút Sync tải lại thư mục. More tăng số thư từ 50 lên tối đa 1.000 mỗi tài khoản. Tìm kiếm theo người gửi, tài khoản và tiêu đề đã tải.

## Giới hạn bản thử nghiệm

Bản thử nghiệm, chưa kiểm thử với máy chủ thật trong đợt này. Có thêm IMAP TLS cổng 993 và SMTP STARTTLS cổng 587 cấu hình thủ công. Thư mục Archive tùy máy chủ. Xem [đối chiếu tính năng và phím tắt](FEATURES.vi.md).

## Phát triển

Cài Rust stable MSVC, Visual Studio Build Tools C++ và Windows SDK. Chạy .\build.ps1 trong PowerShell từ thư mục dự án để kiểm thử và tạo dist. Cargo có cảnh báo tương thích Rust tương lai cho imap-proto 0.10.2. Tạo lại icon bằng Python và Pillow với python packaging/icon.py.






Windows DPAPI bảo vệ accounts.bin, library.bin và outbox.bin. Phần mềm khác chạy cùng quyền người dùng có thể giải mã. Vào Actions để xóa và tắt bản sao ngoại tuyến. Thư nháp và thư chờ gửi được lưu riêng. Sau khi xác nhận gửi, có 10 giây để bấm Ctrl+Z tại hộp thư. Thư đến hạn khi đóng ứng dụng sẽ được xử lý khi mở lại. Kiểm tra Sent trước khi thử gửi lại nếu kết quả chưa rõ.

## Đọc thư trong bản 0.9.1

RustMail dùng litehtml để dàn trang thư EWS và MIME trên một luồng nền. Win32 hiển thị bằng Direct2D và DirectWrite. Chọn Text view để bôi đen và sao chép qua RichEdit. Thư quá lớn hoặc quá phức tạp tự chuyển sang chế độ này. Không dùng WebView2, chạy script hay tự tải tài nguyên ngoài. Liên kết HTTP(S) cần xác nhận. Hiển thị ảnh PNG và JPEG nhúng qua CID. Chưa hỗ trợ ảnh từ xa và một số hiệu ứng CSS. Cần công cụ biên dịch C++ MSVC. Giấy phép nằm trong THIRD-PARTY.txt.

## Thao tác với thư

Bấm kẹp giấy dưới ngày gửi để lưu từng tệp với tên mới. Exchange tải tệp theo yêu cầu. IMAP giải mã tệp khi mở thư. Giới hạn 20 MiB tổng tệp gửi và 20 MiB tệp giải mã cho mỗi thư IMAP. Chưa hỗ trợ mục Outlook đính kèm dạng ItemAttachment. Nếu tải tệp lên Exchange thất bại, thư có thể còn trong Drafts.

Reply all trả lời người gửi hoặc Reply-To và các địa chỉ To/Cc khác. Forward kèm tệp và trích nội dung dạng văn bản. Nhập các địa chỉ cách nhau bằng dấu phẩy hoặc chấm phẩy. Bấm To, Cc hoặc Bcc để chọn gợi ý từ danh sách thư hiện tại của tài khoản gửi. Attach thêm từng tệp. Bấm số lượng để gỡ tệp. Settings quản lý tài khoản, thông báo và chữ ký văn bản.

## Tính năng nâng cao
Xem [hướng dẫn 0.9.1](FEATURES.vi.md) về ảnh CID PNG/JPEG, nhóm hội thoại, nhãn trên máy, phím tắt, lịch sử tùy chọn và JMAP thử nghiệm. Không tự tải lịch sử khi nâng cấp.

## Thông báo Windows

Dùng Setup để đăng ký định danh RustMail.Desktop trong shortcut Start. Mở Settings, chọn tài khoản, bật Notifications on rồi lưu. Chọn Test notification để gửi thử một thông báo Windows không chứa dữ liệu thư. Thử nghiệm này độc lập với việc bật báo thư của từng tài khoản. Dùng Win+N trên Windows 11 để xem trung tâm thông báo. Nếu không thấy banner, kiểm tra Settings → System → Notifications → RustMail và Do not disturb của Windows.

Giữ ứng dụng chạy hoặc thu nhỏ. Lần đầu tải hộp thư trống dữ liệu cục bộ chỉ tạo mốc so sánh. Mỗi lần làm mới có thư mới chưa đọc sẽ báo theo tài khoản, không đưa nội dung hoặc chủ đề ra màn hình. Hiện chưa mở thư bằng cách bấm thông báo. Khi Windows không cung cấp được API toast, ứng dụng thử dùng thông báo khay hệ thống cho thư mới. Nếu Windows tắt thông báo, ứng dụng tôn trọng trạng thái này.
