/** Texts for `IpcError.fields`: `field.<field>.<reason>`, or `field.<reason>` when the field needs no own text. */
const en = {
  'field.required': 'This is needed.',
  'field.tooLong': 'This text is too long.',
  'field.format': 'This contains something that cannot be used.',
  'field.invalid': 'Check this.',
  'field.username.format': 'Use 3 to 30 letters without accents, numbers, "_" or ".".',
  'field.username.taken': 'This username is already in use. Choose another one.',
  'field.displayName.tooLong': 'Use at most 50 characters.',
  'field.bio.tooLong': 'Use at most 300 characters.',
  'field.caption.tooLong': 'Use at most 1,000 characters.',
  'field.body.required': 'Write something first.',
  'field.body.tooLong': 'Use at most 500 characters.',
  'field.details.tooLong': 'Use at most 1,000 characters.',
  'field.birthDate.format': 'Enter your date of birth.',
  'field.birthDate.tooYoung': 'FitnessCircle is only for people aged 18 or older for now.',
  'field.acceptsTerms.required': 'Accept the terms to continue.',
  'field.termsVersion.unknown': 'The terms have changed. Update the app and try again.',
  'field.query.tooShort': 'Type at least 3 characters.',
  'field.query.format': 'A username has only letters without accents, numbers, "_" and ".".',
  'field.code.format': 'A code has 10 letters and numbers. Check what you typed.',
  'field.code.limit':
    'You already have 10 open codes. A code lasts 7 days. Cancel your open codes to make a new one.',
  'field.google.unavailable':
    'Google sign-in is not available. Add a Google account in the phone settings, update Google Play services, then try again.',
  'field.google.otherAccount':
    'That was another Google account. Nothing was deleted. Choose the account you use here.',
  'field.signIn.notConfigured': 'Sign-in is not set up in this version of the app.',
  'field.account.notDeleted': 'The server refused the deletion. Nothing was deleted. Try again.',
  'field.account.maybeDeleted':
    'The server did not answer. Your request to delete the account may have been accepted. The app asks again by itself when there is a connection. Until then, your records stay on this phone.',
  'field.content.maybeDeleted':
    'The server did not answer. Your content may be deleted already, or not yet. Try again when you have a connection.',
  'field.account.deleting': 'This account is being deleted.',
  'field.wordsRevision.outdated':
    'This was changed in the meantime, so what you entered was not saved. Check it, then save again.',
  'field.privacyRevision.outdated':
    'Who can see or find this was changed in the meantime. Your choice for more people was not saved. Check it, then choose again.',
  'field.run.unfinished': 'A run is not finished. Finish or discard it in the Activity tab first.',
  'field.file.notAnImage': 'This file cannot be used as a picture. Choose another one.',
  'field.file.tooLarge': 'This picture is too large. Choose a smaller one.',
  'field.file.notUploaded': 'The picture did not arrive at the server. Try again.',
  'field.mediaIds.notReady': 'The picture could not be used. Choose it again.',
};

const vi: Record<keyof typeof en, string> = {
  'field.required': 'Bạn cần điền mục này.',
  'field.tooLong': 'Nội dung này quá dài.',
  'field.format': 'Có ký tự không dùng được.',
  'field.invalid': 'Hãy kiểm tra lại mục này.',
  'field.username.format': 'Dùng 3 đến 30 chữ cái không dấu, chữ số, "_" hoặc ".".',
  'field.username.taken': 'Tên người dùng này đã có người dùng. Hãy chọn tên khác.',
  'field.displayName.tooLong': 'Dùng nhiều nhất 50 ký tự.',
  'field.bio.tooLong': 'Dùng nhiều nhất 300 ký tự.',
  'field.caption.tooLong': 'Dùng nhiều nhất 1.000 ký tự.',
  'field.body.required': 'Hãy viết gì đó trước.',
  'field.body.tooLong': 'Dùng nhiều nhất 500 ký tự.',
  'field.details.tooLong': 'Dùng nhiều nhất 1.000 ký tự.',
  'field.birthDate.format': 'Hãy nhập ngày sinh của bạn.',
  'field.birthDate.tooYoung': 'Hiện FitnessCircle chỉ dành cho người từ 18 tuổi trở lên.',
  'field.acceptsTerms.required': 'Hãy đồng ý với điều khoản để tiếp tục.',
  'field.termsVersion.unknown': 'Điều khoản đã thay đổi. Hãy cập nhật ứng dụng rồi thử lại.',
  'field.query.tooShort': 'Hãy gõ ít nhất 3 ký tự.',
  'field.query.format': 'Tên người dùng chỉ có chữ cái không dấu, chữ số, "_" và ".".',
  'field.code.format': 'Mã gồm 10 chữ cái và chữ số. Hãy kiểm tra lại.',
  'field.code.limit':
    'Bạn đang có 10 mã chưa dùng. Mỗi mã có hạn 7 ngày. Hãy hủy các mã đang mở để tạo mã mới.',
  'field.google.unavailable':
    'Chưa đăng nhập bằng Google được. Hãy thêm tài khoản Google trong phần cài đặt của điện thoại, cập nhật Dịch vụ Google Play rồi thử lại.',
  'field.google.otherAccount':
    'Đó là một tài khoản Google khác. Chưa có gì bị xóa. Hãy chọn tài khoản bạn dùng ở đây.',
  'field.signIn.notConfigured': 'Phiên bản ứng dụng này chưa được thiết lập để đăng nhập.',
  'field.account.notDeleted': 'Máy chủ từ chối yêu cầu xóa. Chưa có gì bị xóa. Hãy thử lại.',
  'field.account.maybeDeleted':
    'Máy chủ chưa trả lời. Có thể yêu cầu xóa tài khoản đã được chấp nhận. Ứng dụng sẽ tự gửi lại yêu cầu khi có mạng. Trong lúc chờ, dữ liệu của bạn vẫn còn trên điện thoại này.',
  'field.content.maybeDeleted':
    'Máy chủ chưa trả lời. Nội dung của bạn có thể đã bị xóa hoặc chưa. Hãy thử lại khi có mạng.',
  'field.account.deleting': 'Tài khoản này đang được xóa.',
  'field.wordsRevision.outdated':
    'Nội dung này vừa được thay đổi, nên phần bạn nhập chưa được lưu. Hãy kiểm tra rồi lưu lại.',
  'field.privacyRevision.outdated':
    'Quyền xem hoặc tìm thấy vừa được thay đổi. Lựa chọn cho nhiều người hơn của bạn chưa được lưu. Hãy kiểm tra rồi chọn lại.',
  'field.run.unfinished':
    'Có một buổi chạy chưa kết thúc. Hãy kết thúc hoặc bỏ buổi chạy trong mục Tập luyện trước.',
  'field.file.notAnImage': 'Không dùng được tệp này làm ảnh. Hãy chọn ảnh khác.',
  'field.file.tooLarge': 'Ảnh này quá lớn. Hãy chọn ảnh nhỏ hơn.',
  'field.file.notUploaded': 'Ảnh chưa đến được máy chủ. Hãy thử lại.',
  'field.mediaIds.notReady': 'Không dùng được ảnh này. Hãy chọn lại ảnh.',
};

export const fields = { en, vi };
