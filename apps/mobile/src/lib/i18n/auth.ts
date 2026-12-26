const en = {
  'auth.tagline': 'Share your training with people you trust.',
  'auth.point.private': 'Every photo starts visible only to you.',
  'auth.point.friends': 'Only friends you accept can see what you share.',
  'auth.point.phone':
    'Workouts and health records stay on this phone, unless you choose to use the AI coach.',
  'auth.google': 'Continue with Google',
  'auth.stored':
    'When you sign in, our server stores the email address, name and picture address of your Google account. The app does not show them to anyone.',
  'auth.refused': 'Google sign-in did not work. Try again.',
  'auth.otherRun':
    'A run of another account is not finished. Sign in with that account to finish or discard it.',
  'auth.ended': 'Your session has ended. Sign in again. Your workouts are still on this phone.',
  'auth.deleting': 'This account is being deleted.',
  'auth.deletionRefused':
    'Your account was not deleted, because the server refused it. All your data is still here. You can try again in Settings.',
  'auth.appearance': 'Language and theme',
  'auth.terms': 'Terms',
  'new.title': 'Create your profile',
  'new.username': 'Username',
  'new.username.hint': 'Friends find you by this name. It cannot be changed later.',
  'new.displayName': 'Display name',
  'new.displayName.hint': 'The name shown to other people.',
  'new.birthDate': 'Date of birth',
  'new.birthDate.hint': 'Only used to check your age. It stays on this phone and is not saved.',
  'new.audience': 'New posts are visible only to you until you choose otherwise.',
  'new.terms.read': 'Read the terms',
  'new.terms.accept': 'I accept the terms (draft)',
  'new.create': 'Create profile',
  'new.signOut': 'Use another account',
  'terms.title': 'Terms',
  'terms.draft': 'This is a draft. A lawyer has not reviewed it yet.',
  'terms.1.title': 'Who can use FitnessCircle',
  'terms.1.text': 'You must be 18 or older. Use one account that belongs to you.',
  'terms.2.title': 'What you share',
  'terms.2.text':
    'Your photos and words stay yours. You allow us to store them and show them to the people you choose. Share only pictures you may share.',
  'terms.3.title': 'How to treat others',
  'terms.3.text':
    'No harassment, sexual content, violence, spam or private information about other people. Reported content can be removed.',
  'terms.4.title': 'Health and safety',
  'terms.4.text':
    'The figures in the app are not medical advice. Ask a doctor when you have a health question.',
  'terms.5.title': 'Your data',
  'terms.5.text':
    'Workouts and health records stay on your phone, unless you choose to share a number or to use the AI coach. When you sign in, our server stores the email address, name and picture address of your Google account, and the IP address and device information of each sign-in. The app does not show them to anyone. You can delete your posts or your whole account in Settings at any time.',
  'terms.6.title': 'Test version',
  'terms.6.text': 'This is an early version. It can have faults or be unavailable at times.',
  'signOut.action': 'Sign out',
  'signOut.title': 'Sign out?',
  'signOut.lost': 'Drafts, unsent posts, saved pictures and saved posts are removed from this phone.',
  'signOut.unsent.one': '{count} post has not been sent yet. It will be deleted.',
  'signOut.unsent.other': '{count} posts have not been sent yet. They will be deleted.',
  'signOut.kept': 'Your workouts stay on this phone and appear again when you sign in with this account.',
};

const vi: Record<keyof typeof en, string> = {
  'auth.tagline': 'Chia sẻ việc tập luyện với những người bạn tin tưởng.',
  'auth.point.private': 'Mọi ảnh ban đầu chỉ mình bạn xem được.',
  'auth.point.friends': 'Chỉ bạn bè bạn đã đồng ý mới xem được những gì bạn chia sẻ.',
  'auth.point.phone':
    'Buổi tập và dữ liệu sức khỏe chỉ nằm trên điện thoại này, trừ khi bạn chọn dùng AI coaching.',
  'auth.google': 'Tiếp tục với Google',
  'auth.stored':
    'Khi bạn đăng nhập, máy chủ của chúng tôi lưu địa chỉ email, tên và địa chỉ ảnh của tài khoản Google. Ứng dụng không hiện những thông tin này cho ai.',
  'auth.refused': 'Đăng nhập bằng Google không thành công. Hãy thử lại.',
  'auth.otherRun':
    'Buổi chạy của một tài khoản khác chưa kết thúc. Hãy đăng nhập bằng tài khoản đó để kết thúc hoặc bỏ buổi chạy.',
  'auth.ended': 'Phiên đăng nhập đã hết. Hãy đăng nhập lại. Các buổi tập vẫn còn trên điện thoại này.',
  'auth.deleting': 'Tài khoản này đang được xóa.',
  'auth.deletionRefused':
    'Tài khoản của bạn chưa bị xóa vì máy chủ từ chối yêu cầu. Mọi dữ liệu vẫn còn. Bạn có thể thử lại trong Cài đặt.',
  'auth.appearance': 'Ngôn ngữ và giao diện',
  'auth.terms': 'Điều khoản',
  'new.title': 'Tạo hồ sơ của bạn',
  'new.username': 'Tên người dùng',
  'new.username.hint': 'Bạn bè tìm bạn bằng tên này. Sau này không đổi được.',
  'new.displayName': 'Tên hiển thị',
  'new.displayName.hint': 'Tên mà người khác nhìn thấy.',
  'new.birthDate': 'Ngày sinh',
  'new.birthDate.hint': 'Chỉ dùng để kiểm tra tuổi. Ngày sinh không rời khỏi điện thoại và không được lưu.',
  'new.audience': 'Bài mới chỉ mình bạn xem được, cho đến khi bạn chọn khác.',
  'new.terms.read': 'Đọc điều khoản',
  'new.terms.accept': 'Tôi đồng ý với điều khoản (bản nháp)',
  'new.create': 'Tạo hồ sơ',
  'new.signOut': 'Dùng tài khoản khác',
  'terms.title': 'Điều khoản',
  'terms.draft': 'Đây là bản nháp, chưa được luật sư xem xét.',
  'terms.1.title': 'Ai được dùng FitnessCircle',
  'terms.1.text': 'Bạn phải từ 18 tuổi trở lên. Hãy dùng một tài khoản của chính bạn.',
  'terms.2.title': 'Nội dung bạn chia sẻ',
  'terms.2.text':
    'Ảnh và lời viết vẫn là của bạn. Bạn cho phép chúng tôi lưu và hiển thị cho những người bạn chọn. Chỉ chia sẻ ảnh mà bạn có quyền chia sẻ.',
  'terms.3.title': 'Cách cư xử với người khác',
  'terms.3.text':
    'Không quấy rối, không nội dung tình dục, bạo lực, thư rác hay thông tin riêng tư của người khác. Nội dung bị báo cáo có thể bị gỡ.',
  'terms.4.title': 'Sức khỏe và an toàn',
  'terms.4.text':
    'Các con số trong ứng dụng không phải lời khuyên y tế. Hãy hỏi bác sĩ khi có vấn đề sức khỏe.',
  'terms.5.title': 'Dữ liệu của bạn',
  'terms.5.text':
    'Buổi tập và dữ liệu sức khỏe nằm trên điện thoại của bạn. Khi bạn đăng nhập, máy chủ của chúng tôi lưu địa chỉ email, tên và địa chỉ ảnh của tài khoản Google, cùng địa chỉ IP và thông tin thiết bị của mỗi lần đăng nhập. Ứng dụng không hiện những thông tin này cho ai. Bạn có thể xóa bài đăng hoặc cả tài khoản trong phần Cài đặt bất cứ lúc nào.',
  'terms.6.title': 'Phiên bản thử',
  'terms.6.text': 'Đây là phiên bản sớm. Ứng dụng có thể có lỗi hoặc đôi lúc không dùng được.',
  'signOut.action': 'Đăng xuất',
  'signOut.title': 'Đăng xuất?',
  'signOut.lost': 'Bản nháp, bài chưa gửi, ảnh đã lưu và bài đã lưu sẽ bị xóa khỏi điện thoại này.',
  'signOut.unsent.one': '{count} bài chưa gửi xong và sẽ bị xóa.',
  'signOut.unsent.other': '{count} bài chưa gửi xong và sẽ bị xóa.',
  'signOut.kept':
    'Các buổi tập vẫn nằm trên điện thoại này và hiện lại khi bạn đăng nhập bằng tài khoản này.',
};

export const auth = { en, vi };
