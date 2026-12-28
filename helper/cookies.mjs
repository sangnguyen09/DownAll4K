import { rename, mkdir, writeFile } from "node:fs/promises";
import { dirname } from "node:path";

// Sign-in providers open mail, files and payments, and no download needs them: YouTube, for
// example, only uses its own youtube.com cookies.
const IDENTITY_DOMAIN = /(?:^|\.)(?:google\.[a-z.]+|googleapis\.com|live\.com|microsoftonline\.com|microsoft\.com|apple\.com|icloud\.com|paypal\.com)$/;
const clean = (value) => String(value ?? "").replace(/[\t\r\n]/g, "");

/** Converts browser cookies to the Netscape format that yt-dlp reads. */
export function toNetscape(cookies) {
  const rows = cookies
    .filter(({ domain, name }) => domain && name && !IDENTITY_DOMAIN.test(domain.toLowerCase().replace(/^\./, "")))
    .map((cookie) => [
      clean(cookie.domain),
      cookie.domain.startsWith(".") ? "TRUE" : "FALSE",
      clean(cookie.path) || "/",
      cookie.secure ? "TRUE" : "FALSE",
      Math.max(0, Math.trunc(Number(cookie.expires) || 0)),
      clean(cookie.name),
      clean(cookie.value),
    ].join("\t"));
  return { count: rows.length, text: ["# Netscape HTTP Cookie File", "", ...rows, ""].join("\n") };
}

export async function saveCookies(context, destination) {
  const { count, text } = toNetscape(await context.cookies());
  if (!count) return 0;
  await mkdir(dirname(destination), { recursive: true });
  await writeFile(`${destination}.tmp`, text, { mode: 0o600 });
  await rename(`${destination}.tmp`, destination);
  return count;
}
