# Web page: delete an account

Text of `services/api/pages/delete-account.html`, served at `https://fitness-api.fluxion.vn/api/v1/pages/delete-account`. Rules for serving it are in the [design](../phase-5-design.md#api). `{contact}` is the owner's address. The page `privacy.html` is made from the [policy draft](privacy-policy-draft.md).

Google Play demands that the page names the app as in the store, shows the way clearly, says what is deleted and what is kept, and does not require installing the app again ([source](https://support.google.com/googleplay/android-developer/answer/13327111)).

## English

> # Delete your FitnessCircle account
>
> **In the app.** Open Settings, then "Delete account". This works at once.
>
> **Without the app.** Write to {contact} **from the Google address that you used to sign in**, with the subject "Delete my FitnessCircle account". Do not send a password, an identity document or health data. We answer with a question to that address, to be sure that it is you. After your reply we delete the account within 7 days.
>
> **What is deleted**
>
> - at once for everyone else: your profile, posts, pictures, comments, reactions, friends and requests, and in groups your challenges, events, shared numbers and answers. Groups that you own are deleted for everyone. The app names them first and lets you hand them over
> - within 30 days from our server: all of this and your sign-in details (Google email address, name, picture address, times and addresses of sign-ins)
>
> **What is kept, and for how long**
>
> - Backups of the server hold older copies for 14 days. If a backup has to be used, deleted accounts are deleted again before the server starts.
> - A list with the number of the deleted account and the time, without your name, so that a backup does not bring you back.
> - Reports about abuse, without the identity of the person who reported and without their words, for one year after closing.
> - Your email to us, until your request is finished.
>
> **Your workouts and health data** are not on our server, except a number that you share in a challenge. They are only on your phone. Removing the app deletes them. Files that you saved yourself stay where you put them.
>
> **Only some of your data.** In the app you can delete single posts, comments and pictures, or all of them, without deleting the account.
>
> This page uses no cookies and no scripts, and we keep nothing about your visit. Cloudflare delivers the page and sees your internet address.

## Tiếng Việt

> # Xóa tài khoản FitnessCircle
>
> **Trong ứng dụng.** Mở Cài đặt, rồi chọn "Xóa tài khoản". Có hiệu lực ngay.
>
> **Khi không còn ứng dụng.** Gửi email đến {contact} **từ đúng địa chỉ Google bạn đã dùng để đăng nhập**, tiêu đề "Xóa tài khoản FitnessCircle của tôi". Đừng gửi mật khẩu, giấy tờ tùy thân hay dữ liệu sức khỏe. Chúng tôi sẽ gửi lại một câu hỏi đến địa chỉ đó để chắc chắn đó là bạn. Sau khi bạn trả lời, chúng tôi xóa tài khoản trong vòng 7 ngày.
>
> **Những gì bị xóa**
>
> - ngay lập tức đối với mọi người khác: hồ sơ, bài đăng, ảnh, bình luận, lượt thả cảm xúc, bạn bè và lời mời, và trong nhóm: thử thách, sự kiện, con số đã chia sẻ và câu trả lời của bạn. Nhóm bạn làm chủ bị xóa với tất cả mọi người. Ứng dụng nêu tên các nhóm trước và cho bạn chuyển quyền
> - trong vòng 30 ngày trên máy chủ: tất cả những thứ trên và thông tin đăng nhập (email Google, tên, địa chỉ ảnh, thời gian và địa chỉ của các lần đăng nhập)
>
> **Những gì được giữ và trong bao lâu**
>
> - Bản sao lưu của máy chủ giữ bản cũ trong 14 ngày. Nếu phải dùng bản sao lưu, các tài khoản đã xóa sẽ bị xóa lại trước khi máy chủ hoạt động.
> - Danh sách gồm mã số tài khoản đã xóa và thời gian, không có tên bạn, để bản sao lưu không đưa bạn trở lại.
> - Báo cáo vi phạm, không kèm danh tính và lời của người báo cáo, trong một năm sau khi xử lý xong.
> - Email bạn gửi cho chúng tôi, cho đến khi xử lý xong yêu cầu.
>
> **Buổi tập và dữ liệu sức khỏe của bạn** không nằm trên máy chủ của chúng tôi, trừ con số bạn chia sẻ trong thử thách. Chúng chỉ ở trên điện thoại của bạn. Gỡ ứng dụng là xóa chúng. Các tệp bạn tự lưu vẫn ở nơi bạn đã cất.
>
> **Chỉ xóa một phần.** Trong ứng dụng, bạn có thể xóa từng bài đăng, bình luận, ảnh, hoặc tất cả, mà không xóa tài khoản.
>
> Trang này không dùng cookie hay mã chạy, và chúng tôi không lưu gì về lượt truy cập của bạn. Cloudflare phân phối trang và thấy địa chỉ internet của bạn.

## How the operator handles a request

The sender's address of an email can be forged. Therefore:

1. Write a **new** email to the address, not a reply through the button, with a made-up number, and ask whether the account is to be deleted. Say that it cannot be undone.
2. Go on only when the answer contains the number.
3. In the API's container run `find-account` and type the address. Then run `erase-account <user-id>`.
4. Write that it is done, and delete the emails.

An address that is not found: answer that there is no account with it. Do not say more about anybody else. A person who no longer has the Google address cannot be checked this way; the owner decides, and in doubt nothing is deleted.

The periods "7 days" for an answer and "one year" for reports are promises. The owner must be able to keep them before the page is public.
