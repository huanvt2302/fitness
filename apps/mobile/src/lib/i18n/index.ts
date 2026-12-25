const en = {
  'app.loading': 'Loading',
  'app.version': 'Version',
  'app.database': 'Database version',
  'app.retry': 'Try again',
  'test.title': 'Test records',
  'test.add': 'Save a test record',
  'test.addInvalid': 'Send an invalid record',
  'test.empty': 'No records yet',
  'test.unavailable': 'Distance not available',
  'error.validation': 'Check the highlighted information.',
  'error.unauthenticated': 'Sign in to continue.',
  'error.notFound': 'This item is not available.',
  'error.conflict': 'This changed in the meantime. Refresh and try again.',
  'error.offline': 'You are offline. Check your connection.',
  'error.rateLimited': 'Too many attempts. Wait a moment.',
  'error.permissionDenied': 'This needs a permission that is turned off.',
  'error.capabilityUnavailable': 'This phone does not support this feature.',
  'error.storage': 'The phone could not save or read data. Check free space.',
  'error.internal': 'Something went wrong. Try again.',
};

export type MessageKey = keyof typeof en;

const vi: Record<MessageKey, string> = {
  'app.loading': 'Đang tải',
  'app.version': 'Phiên bản',
  'app.database': 'Phiên bản dữ liệu',
  'app.retry': 'Thử lại',
  'test.title': 'Bản ghi thử',
  'test.add': 'Lưu một bản ghi thử',
  'test.addInvalid': 'Gửi một bản ghi sai',
  'test.empty': 'Chưa có bản ghi nào',
  'test.unavailable': 'Không có quãng đường',
  'error.validation': 'Hãy kiểm tra lại thông tin.',
  'error.unauthenticated': 'Hãy đăng nhập để tiếp tục.',
  'error.notFound': 'Mục này không còn khả dụng.',
  'error.conflict': 'Dữ liệu vừa thay đổi. Hãy tải lại và thử lại.',
  'error.offline': 'Bạn đang ngoại tuyến. Hãy kiểm tra kết nối.',
  'error.rateLimited': 'Quá nhiều lần thử. Hãy đợi một lát.',
  'error.permissionDenied': 'Tính năng này cần một quyền đang bị tắt.',
  'error.capabilityUnavailable': 'Điện thoại này không hỗ trợ tính năng này.',
  'error.storage': 'Điện thoại không lưu hoặc đọc được dữ liệu. Hãy kiểm tra dung lượng trống.',
  'error.internal': 'Đã xảy ra lỗi. Hãy thử lại.',
};

export const messages = { en, vi };
export type Locale = keyof typeof messages;

export function pickLocale(languages: readonly string[]): Locale {
  return languages[0]?.toLowerCase().startsWith('vi') ? 'vi' : 'en';
}

export const locale: Locale = pickLocale(navigator.languages);

export function t(key: MessageKey, from: Locale = locale): string {
  return messages[from][key];
}

/** Keys that come from Rust are checked at run time. */
export function translateKey(key: string, from: Locale = locale): string {
  return key in messages[from] ? t(key as MessageKey, from) : t('error.internal', from);
}
