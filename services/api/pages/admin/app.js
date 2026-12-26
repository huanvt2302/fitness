// The administration of FitnessCircle. It only shows and sends values: every rule and every right is checked by
// the server. The access token stays in this variable, so closing or reloading the page signs out.

export const TEXTS = {
  vi: {
    title: "Quản trị",
    signIn: "Đăng nhập",
    "signIn.about":
      "Dùng tài khoản Google mà bạn đăng nhập trong ứng dụng. Chỉ quản trị viên mới vào được.",
    "signIn.busy": "Đang đăng nhập…",
    "signIn.failed": "Không đăng nhập được. Hãy thử lại.",
    "signIn.google":
      "Không tải được nút đăng nhập của Google. Hãy kiểm tra mạng hoặc trình chặn quảng cáo rồi tải lại trang.",
    "signIn.ended": "Phiên đăng nhập đã hết. Hãy đăng nhập lại.",
    notAdmin: "Tài khoản này không có quyền quản trị.",
    signOut: "Đăng xuất",
    ai: "Dịch vụ AI",
    "state.on": "AI coaching đang bật",
    "state.off": "AI coaching đang tắt",
    about:
      "Dịch vụ bạn chọn ở đây trả lời cho mọi người dùng AI coaching trong ứng dụng. Họ tính tiền cho bạn, nên hãy đặt cả giới hạn chi tiêu bên đó. Khi đổi dịch vụ, mọi người phải đồng ý lại.",
    noSecret:
      "Máy chủ chưa lưu được khóa. Hãy đặt AI_SECRET trên máy chủ rồi khởi động lại theo hướng dẫn.",
    provider: "Dịch vụ",
    "provider.COMPATIBLE": "Dịch vụ khác tương thích OpenAI",
    paid: "Hãy dùng gói Google trả phí. Nếu không, Google có thể dùng nội dung gửi đi để cải thiện sản phẩm và có người đọc.",
    address: "Địa chỉ",
    "address.hint": "Bắt đầu bằng https:// và thường kết thúc bằng /v1.",
    key: "Khóa bí mật",
    "key.saved":
      "Khóa đã lưu kết thúc bằng {end}. Để trống nếu muốn giữ khóa này.",
    "key.saved.short": "Đã lưu một khóa. Để trống nếu muốn giữ khóa này.",
    "key.unreadable": "Không đọc được khóa đã lưu nữa. Hãy nhập lại.",
    "key.new":
      "Lấy khóa tại {place}. Khóa được mã hóa khi lưu và không hiện lại.",
    "key.service": "dịch vụ đó",
    models: "Tải danh sách mô hình",
    "models.none": "Dịch vụ không có mô hình nào dùng được với khóa này.",
    model: "Mô hình",
    "model.choose": "Chọn mô hình",
    "model.hint": "Tải danh sách để chọn, hoặc nhập đúng tên mô hình.",
    limit: "Số lượt mỗi người mỗi ngày",
    "limit.hint":
      "Từ 1 đến 50. Ngày mới bắt đầu lúc 0 giờ UTC (7 giờ sáng Việt Nam).",
    on: "Bật AI coaching cho mọi người",
    save: "Lưu",
    saved: "Đã lưu.",
    test: "Thử cài đặt đã lưu",
    "test.done": "Dịch vụ trả lời sau {seconds} giây.",
    use: "Lượng sử dụng",
    "use.today": "Hôm nay",
    "use.month": "30 ngày",
    "use.requests": "Số lượt",
    "use.people": "Số người",
    "use.inputTokens": "Token gửi đi",
    "use.outputTokens": "Token nhận về",
    "use.note":
      "Chỉ giữ các con số trong 60 ngày. Nội dung gửi và nhận không được lưu.",
    "error.network": "Không kết nối được với máy chủ. Hãy thử lại.",
    "error.tooMany": "Bạn thử quá nhiều lần. Hãy đợi một lúc rồi thử lại.",
    "error.other": "Có lỗi xảy ra. Hãy thử lại.",
    "ai.noSecret":
      "Máy chủ chưa lưu được khóa. Hãy đặt AI_SECRET trên máy chủ.",
    "ai.noKey": "Hãy nhập khóa bí mật và lưu trước.",
    "ai.keyRefused": "Dịch vụ từ chối khóa này. Hãy kiểm tra lại.",
    "ai.modelUnknown": "Dịch vụ không có mô hình này. Hãy chọn mô hình khác.",
    "ai.noCredit":
      "Tài khoản dịch vụ hết tiền hoặc gói không cho phép. Hãy kiểm tra bên đó.",
    "ai.busy": "AI đang bận. Hãy thử lại sau một phút.",
    "ai.unreachable": "Hiện chưa dùng được dịch vụ AI. Hãy thử lại sau.",
    "ai.slow": "AI trả lời quá lâu. Hãy thử lại.",
    "ai.declined": "AI từ chối trả lời yêu cầu này.",
    "ai.badAnswer":
      "Câu trả lời của AI không dùng được. Hãy thử lại hoặc chọn mô hình khác.",
    "apiKey.required": "Hãy nhập khóa bí mật.",
    "apiKey.format":
      "Đây không giống một khóa. Hãy chép lại, không có dấu cách.",
    "address.format": "Hãy nhập địa chỉ công khai bắt đầu bằng https://.",
    "dailyLimit.outOfRange": "Hãy nhập từ 1 đến 50.",
    "model.required": "Hãy chọn mô hình.",
    "model.format": "Đây không phải tên mô hình.",
  },
  en: {
    title: "Administration",
    signIn: "Sign in",
    "signIn.about":
      "Use the Google account that you sign in with in the app. Only administrators can enter.",
    "signIn.busy": "Signing in…",
    "signIn.failed": "Signing in did not work. Try again.",
    "signIn.google":
      "Google's sign-in button could not be loaded. Check the connection or an ad blocker, then reload the page.",
    "signIn.ended": "You were signed out. Sign in again.",
    notAdmin: "This account is not an administrator.",
    signOut: "Sign out",
    ai: "AI service",
    "state.on": "The AI coach is on",
    "state.off": "The AI coach is off",
    about:
      "The service you choose here answers for everyone who uses the AI coach in the app. It charges you, so also set a spending limit there. After a change of the service everyone is asked to agree again.",
    noSecret:
      "The server cannot store a key yet. Set AI_SECRET on the server and restart it, as its guide describes.",
    provider: "Service",
    "provider.COMPATIBLE": "Another one that works like OpenAI",
    paid: "Use a paid Google plan. Without one, Google may use what is sent to improve its products, and people may read it.",
    address: "Address",
    "address.hint": "Begins with https:// and often ends with /v1.",
    key: "Secret key",
    "key.saved": "The saved key ends with {end}. Leave this empty to keep it.",
    "key.saved.short": "A key is saved. Leave this empty to keep it.",
    "key.unreadable": "The saved key cannot be read any more. Enter it again.",
    "key.new":
      "You get one from {place}. It is stored encrypted and never shown again.",
    "key.service": "the service",
    models: "Load the models",
    "models.none": "The service has no usable model for this key.",
    model: "Model",
    "model.choose": "Choose a model",
    "model.hint": "Load the models to choose one, or enter its exact name.",
    limit: "Requests a day for each person",
    "limit.hint": "1 to 50. The day begins at midnight UTC.",
    on: "The AI coach is on for everyone",
    save: "Save",
    saved: "Saved.",
    test: "Test the saved settings",
    "test.done": "The service answered in {seconds} s.",
    use: "Use",
    "use.today": "Today",
    "use.month": "30 days",
    "use.requests": "Requests",
    "use.people": "People",
    "use.inputTokens": "Tokens sent",
    "use.outputTokens": "Tokens received",
    "use.note":
      "Only numbers are kept, for 60 days. What people send and receive is not stored.",
    "error.network": "The server cannot be reached. Try again.",
    "error.tooMany": "Too many tries. Wait a while, then try again.",
    "error.other": "Something went wrong. Try again.",
    "ai.noSecret": "The server cannot store a key yet. Set AI_SECRET there.",
    "ai.noKey": "Enter the secret key and save first.",
    "ai.keyRefused": "The service refused the key. Check it.",
    "ai.modelUnknown":
      "The service does not know this model. Choose another one.",
    "ai.noCredit":
      "The service has no credit left or your plan does not allow this. Check the account there.",
    "ai.busy": "The AI is busy. Try again in a minute.",
    "ai.unreachable":
      "The AI service cannot be used at the moment. Try again later.",
    "ai.slow": "The AI took too long. Try again.",
    "ai.declined": "The AI did not want to answer this.",
    "ai.badAnswer":
      "The AI gave an answer that cannot be used. Try again or choose another model.",
    "apiKey.required": "Enter the secret key.",
    "apiKey.format":
      "This does not look like a key. Copy it again without spaces.",
    "address.format": "Enter a public address that begins with https://.",
    "dailyLimit.outOfRange": "Enter 1 to 50.",
    "model.required": "Choose a model.",
    "model.format": "This is not the name of a model.",
  },
};
const PLACES = {
  GOOGLE: "aistudio.google.com",
  ANTHROPIC: "platform.claude.com",
  OPENAI: "platform.openai.com",
};
const FIELDS = ["address", "apiKey", "model", "dailyLimit"];
const GOOGLE = "https://accounts.google.com/gsi/client";

const at = (id) => document.getElementById(id);
const { client, auth } = document.body.dataset;
let language = navigator.language.startsWith("vi") ? "vi" : "en";
let token = null;
let settings = null;
/** Messages are kept as keys, so that they follow a change of the language. */
const messages = new Map();

function t(key, values = {}) {
  const text = TEXTS[language][key] ?? TEXTS[language]["error.other"];
  return text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? "");
}

function say(id, key, values) {
  if (key) messages.set(id, [key, values]);
  else messages.delete(id);
  at(id).textContent = key ? t(key, values) : "";
}

class Problem extends Error {
  constructor(key, field) {
    super(key);
    this.key = key;
    this.field = field;
  }
}

async function send(address, options) {
  try {
    // Longer than the server waits for an AI service.
    return await fetch(address, {
      ...options,
      cache: "no-store",
      signal: AbortSignal.timeout(100_000),
    });
  } catch {
    throw new Problem("error.network");
  }
}

async function call(method, path, body) {
  const response = await send(`/api/v1${path}`, {
    method,
    headers: {
      authorization: `Bearer ${token}`,
      ...(body && { "content-type": "application/json" }),
    },
    body: body && JSON.stringify(body),
  });
  const answer = await response.json().catch(() => null);
  if (response.ok && answer) return answer;
  if (response.status === 401) {
    leave("signIn.ended");
    throw new Problem("signIn.ended");
  }
  if (response.status === 429) throw new Problem("error.tooMany");
  if (response.status === 404) throw new Problem("notAdmin");
  const { field, reason } = answer?.fields?.[0] ?? {};
  const key = `${field}.${reason}`;
  throw new Problem(key in TEXTS.en ? key : "error.other", field);
}

/** One action at a time for each button. Every error becomes words, at its field when the page has it. */
async function run(button, errorId, action) {
  if (button.disabled) return;
  for (const id of [
    ...FIELDS.map((field) => `${field}-error`),
    "load-error",
    "form-error",
    "form-status",
  ])
    say(id);
  FIELDS.forEach((field) => at(field).removeAttribute("aria-invalid"));
  button.disabled = true;
  try {
    await action();
  } catch (error) {
    const known = error instanceof Problem;
    if (known && FIELDS.includes(error.field)) {
      say(`${error.field}-error`, error.key);
      at(error.field).setAttribute("aria-invalid", "true");
      (error.field === "model" && !at("model-list").hidden
        ? at("model-list")
        : at(error.field)
      ).focus();
    } else {
      say(errorId, known ? error.key : "error.other");
    }
  } finally {
    button.disabled = false;
  }
}

// Signing in

const hex = (bytes) =>
  [...new Uint8Array(bytes)]
    .map((byte) => byte.toString(16).padStart(2, "0"))
    .join("");

/** Google signs the hash and the sign-in service gets the nonce itself, so a stolen answer is of no use. */
async function askGoogle() {
  const nonce = hex(crypto.getRandomValues(new Uint8Array(32)));
  const hash = hex(
    await crypto.subtle.digest("SHA-256", new TextEncoder().encode(nonce)),
  );
  const { id } = window.google.accounts;
  id.initialize({
    client_id: client,
    nonce: hash,
    auto_select: false,
    callback: ({ credential }) => void enter(credential, nonce),
  });
  showGoogle();
}

function showGoogle() {
  if (!window.google || token) return;
  at("google").replaceChildren();
  const look = {
    type: "standard",
    theme: "outline",
    size: "large",
    shape: "pill",
    locale: language,
  };
  window.google.accounts.id.renderButton(at("google"), look);
}

async function enter(credential, nonce) {
  say("welcome-error");
  say("welcome-status", "signIn.busy");
  try {
    const response = await send(`${auth}/token?grant_type=id_token`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ provider: "google", id_token: credential, nonce }),
    });
    const answer = await response.json().catch(() => null);
    if (!response.ok || !answer?.access_token)
      throw new Problem("signIn.failed");
    token = answer.access_token;
    show(await call("GET", "/admin/ai"));
    at("welcome").hidden = true;
    at("admin").hidden = at("leave").hidden = false;
    at("provider").focus();
  } catch (error) {
    if (token) leave(error instanceof Problem ? error.key : "error.other");
    else {
      say(
        "welcome-error",
        error instanceof Problem ? error.key : "error.other",
      );
      void askGoogle();
    }
  }
  say("welcome-status");
}

/** Ends this session only; the phone stays signed in. */
function leave(why) {
  const old = token;
  token = settings = null;
  at("apiKey").value = "";
  at("admin").hidden = at("leave").hidden = true;
  at("welcome").hidden = false;
  say("welcome-error", why);
  if (old) {
    const headers = { authorization: `Bearer ${old}` };
    send(`${auth}/logout?scope=local`, { method: "POST", headers }).catch(
      () => {},
    );
  }
  void askGoogle();
}

// The form

const address = () =>
  at("provider").value === "COMPATIBLE" ? at("address").value.trim() : "";
const key = () => at("apiKey").value.trim() || null;

function setModels(models) {
  const [list, input] = [at("model-list"), at("model")];
  const model = input.value;
  const option = (id, text) =>
    Object.assign(document.createElement("option"), {
      value: id,
      textContent: text,
    });
  const others = models.some(({ id }) => id === model)
    ? []
    : [option(model, model || t("model.choose"))];
  list.replaceChildren(
    ...others,
    ...models.map(({ id, name }) =>
      option(id, name && name !== id ? `${name} (${id})` : id),
    ),
  );
  list.value = model;
  list.hidden = models.length === 0;
  input.hidden = at("model-hint").hidden = models.length > 0;
  document.querySelector('label[data-t="model"]').htmlFor = models.length
    ? "model-list"
    : "model";
}

function showHints() {
  const provider = at("provider").value;
  at("address-part").hidden = provider !== "COMPATIBLE";
  at("paid").hidden = provider !== "GOOGLE";
  const isSame =
    provider === settings.provider && address() === settings.address;
  if (isSame && settings.keyEnd)
    say("apiKey-hint", "key.saved", { end: settings.keyEnd });
  else if (isSame && settings.keyEnd !== null)
    say("apiKey-hint", "key.saved.short");
  else if (!settings.isKeyReadable) say("apiKey-hint", "key.unreadable");
  else
    say("apiKey-hint", "key.new", {
      place: PLACES[provider] ?? t("key.service"),
    });
}

function showWords() {
  document.documentElement.lang = language;
  document.title = `${t("title")} · FitnessCircle`;
  document
    .querySelectorAll("[data-t]")
    .forEach((element) => (element.textContent = t(element.dataset.t)));
  at("language").textContent = language === "vi" ? "English" : "Tiếng Việt";
  at("language").lang = language === "vi" ? "en" : "vi";
  if (settings) {
    showHints();
    showState();
  }
  messages.forEach(
    ([key, values], id) => (at(id).textContent = t(key, values)),
  );
}

function showState() {
  at("state").textContent = t(settings.isOn ? "state.on" : "state.off");
  at("state").classList.toggle("on", settings.isOn);
  at("no-secret").hidden = settings.hasSecret;
  at("form").hidden = !settings.hasSecret;
  at("test").hidden = settings.keyEnd === null || !settings.model;
  const number = new Intl.NumberFormat(language);
  at("use").replaceChildren(
    ...["requests", "people", "inputTokens", "outputTokens"].map((name) => {
      const row = document.createElement("tr");
      const head = Object.assign(document.createElement("th"), {
        scope: "row",
        textContent: t(`use.${name}`),
      });
      const cells = [settings.today, settings.month].map((use) =>
        Object.assign(document.createElement("td"), {
          textContent: number.format(use[name]),
        }),
      );
      row.append(head, ...cells);
      return row;
    }),
  );
}

function show(now) {
  settings = now;
  at("provider").value = now.provider;
  at("address").value = now.address;
  at("apiKey").value = "";
  at("model").value = now.model;
  at("dailyLimit").value = now.dailyLimit;
  at("isOn").checked = now.isOn;
  setModels([]);
  showHints();
  showState();
}

at("provider").addEventListener("change", () => {
  at("apiKey").value = "";
  at("model").value =
    at("provider").value === settings.provider ? settings.model : "";
  setModels([]);
  showHints();
});
at("address").addEventListener("input", showHints);
at("model-list").addEventListener(
  "change",
  () => (at("model").value = at("model-list").value),
);
at("load").addEventListener("click", () =>
  run(at("load"), "load-error", async () => {
    const wanted = {
      provider: at("provider").value,
      address: address(),
      apiKey: key(),
    };
    const models = await call("POST", "/admin/ai/models", wanted);
    // Another service may have been chosen meanwhile.
    if (wanted.provider !== at("provider").value) return;
    setModels(models);
    if (models.length === 0) throw new Problem("models.none");
    at("model-list").focus();
  }),
);
at("form").addEventListener("submit", (event) => {
  event.preventDefault();
  void run(at("save"), "form-error", async () => {
    const dailyLimit = Number(at("dailyLimit").value);
    if (!Number.isInteger(dailyLimit) || dailyLimit < 0)
      throw new Problem("dailyLimit.outOfRange", "dailyLimit");
    show(
      await call("PUT", "/admin/ai", {
        isOn: at("isOn").checked,
        provider: at("provider").value,
        address: address(),
        model: at("model").value.trim(),
        apiKey: key(),
        dailyLimit,
      }),
    );
    say("form-status", "saved");
  });
});
at("test").addEventListener("click", () =>
  run(at("test"), "form-error", async () => {
    const { ms } = await call("POST", "/admin/ai/test");
    const seconds = new Intl.NumberFormat(language, {
      maximumFractionDigits: 1,
    }).format(ms / 1000);
    say("form-status", "test.done", { seconds });
  }),
);
at("leave").addEventListener("click", () => leave());
at("language").addEventListener("click", () => {
  language = language === "vi" ? "en" : "vi";
  showWords();
  showGoogle();
});

showWords();
at("welcome").hidden = false;
const script = Object.assign(document.createElement("script"), {
  src: GOOGLE,
  async: true,
});
script.addEventListener("load", () => void askGoogle());
script.addEventListener("error", () => say("welcome-error", "signIn.google"));
document.head.append(script);
