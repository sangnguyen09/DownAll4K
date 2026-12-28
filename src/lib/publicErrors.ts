export type PublicErrorContext =
  | "browser"
  | "source"
  | "capture"
  | "job"
  | "preset"
  | "settings"
  | "external"
  | "generic";

const messages = {
  vi: {
    browserRelogin: "Phiên đăng nhập trình duyệt không còn hợp lệ. Hãy mở trình duyệt và đăng nhập lại.",
    browserMissing: "Không tìm thấy trình duyệt. Hãy cài Google Chrome rồi thử lại.",
    browserOpen: "Cửa sổ trình duyệt của profile này đang mở. Hãy đóng hẳn trình duyệt (trên Mac bấm Cmd+Q) rồi thử lại.",
    siteRefused: "Trang này đang tạm từ chối yêu cầu từ mạng của bạn. Hãy chờ vài phút, hoặc đăng nhập trang đó trong Profile trình duyệt rồi thử lại.",
    browserFailed: "Không thể thực hiện thao tác với trình duyệt. Hãy thử lại.",
    sourceFailed: "Không thể phân tích liên kết media. Hãy kiểm tra liên kết và thử lại.",
    captureFailed: "Không thể quét media bằng trình duyệt. Hãy thử lại.",
    jobFailed: "Tác vụ không hoàn thành. Hãy kiểm tra đăng nhập trình duyệt rồi thử lại.",
    presetFailed: "Không thể lưu thiết lập tải xuống. Hãy thử lại.",
    settingsFailed: "Không thể lưu cài đặt. Hãy thử lại.",
    externalFailed: "Không thể mở liên kết. Hãy thử lại.",
    toolUpdateFailed: "Chưa cập nhật được yt-dlp. Ứng dụng vẫn dùng bản hiện tại. Hãy kiểm tra mạng và phần mềm diệt virus rồi thử lại.",
    detailsHidden: "Chi tiết kỹ thuật đã được ẩn để bảo vệ thông tin đăng nhập.",
    generic: "Không thể thực hiện thao tác. Hãy thử lại.",
  },
  en: {
    browserRelogin: "The browser session is no longer valid. Open the browser and sign in again.",
    browserMissing: "No supported browser was found. Install Google Chrome and try again.",
    browserOpen: "This profile's browser window is still open. Close the browser completely (Cmd+Q on a Mac), then try again.",
    siteRefused: "The site is temporarily refusing requests from your network. Wait a few minutes, or sign in to it under Browser profiles, then try again.",
    browserFailed: "The browser operation could not be completed. Try again.",
    sourceFailed: "The media link could not be analyzed. Check the link and try again.",
    captureFailed: "Browser media scanning failed. Try again.",
    jobFailed: "The job did not finish. Check the browser sign-in and try again.",
    presetFailed: "Download settings could not be saved. Try again.",
    settingsFailed: "Settings could not be saved. Try again.",
    externalFailed: "The link could not be opened. Try again.",
    toolUpdateFailed: "yt-dlp could not be updated. The app keeps using the current version. Check your network and antivirus, then try again.",
    detailsHidden: "Technical details were hidden to protect sign-in information.",
    generic: "The operation could not be completed. Try again.",
  },
} as const;

function text(language: string) {
  return language === "en" ? messages.en : messages.vi;
}

function looksLikeBrowserAuthError(value: string) {
  return /(cookie|cookies|login required|sign in|not logged in|authentication required|unauthorized|forbidden|fresh login|session expired|csrf|ttwid|passport_csrf|http error 40[13])/i.test(value);
}

export function publicErrorMessage(
  reason: unknown,
  language: string,
  context: PublicErrorContext = "generic",
) {
  const value = String(reason);
  const t = text(language);
  if (value.includes("APP_BROWSER_NOT_FOUND")) return t.browserMissing;
  if (value.includes("APP_BROWSER_OPEN")) return t.browserOpen;
  if (value.includes("APP_SITE_REFUSED")) return t.siteRefused;
  if (value.includes("APP_TOOL_UPDATE_FAILED")) return t.toolUpdateFailed;
  if (value.includes("APP_BROWSER_RELOGIN_REQUIRED")) return t.browserRelogin;
  if (["browser", "source", "capture", "job"].includes(context) && looksLikeBrowserAuthError(value)) {
    return t.browserRelogin;
  }

  switch (context) {
    case "browser": return t.browserFailed;
    case "source": return t.sourceFailed;
    case "capture": return t.captureFailed;
    case "job": return t.jobFailed;
    case "preset": return t.presetFailed;
    case "settings": return t.settingsFailed;
    case "external": return t.externalFailed;
    default: return t.generic;
  }
}

function sanitizeDiagnostic(value: string) {
  return value
    .replace(/(--cookies(?:-from-browser)?|--cookie-store|--password|--username|--add-header)\s+(?:"[^"]*"|'[^']*'|\S+)/gi, "$1 [redacted]")
    .replace(/\b(authorization|bearer|token|password|passwd|api[_-]?key|cookie)\b\s*[:=]\s*[^\s,;]+/gi, "$1=[redacted]")
    .replace(/\bhttps?:\/\/[^\s"']+/gi, "[link]")
    .replace(/(?:[a-z]:\\|\\\\)[^\s"'<>|]+/gi, "[path]")
    .replace(/(?:\/Users|\/home|\/tmp)\/[^\s"'<>]+/gi, "[path]")
    .slice(0, 500);
}

export function publicLogMessage(value: string, language: string) {
  if (value.includes("APP_")) {
    return publicErrorMessage(value, language, "job");
  }
  if (looksLikeBrowserAuthError(value)) {
    return text(language).browserRelogin;
  }
  const sanitized = sanitizeDiagnostic(value);
  if (/\b(cookie|authorization|bearer|token|password|api[_-]?key)\b/i.test(sanitized)) {
    return text(language).detailsHidden;
  }
  return sanitized;
}
