import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir } from "node:fs/promises";
import { homedir } from "node:os";
import { delimiter, join } from "node:path";
import { chromium } from "playwright-core";

export const BROWSER_NOT_FOUND = "APP_BROWSER_NOT_FOUND";

function candidates({ platform, env, home }) {
  if (platform === "win32") {
    const roots = [env.PROGRAMFILES, env["PROGRAMFILES(X86)"], env.LOCALAPPDATA].filter(Boolean);
    return [["chrome", "Google\\Chrome\\Application\\chrome.exe"], ["edge", "Microsoft\\Edge\\Application\\msedge.exe"]]
      .flatMap(([name, path]) => roots.map((root) => [name, `${root}\\${path}`]));
  }
  if (platform === "darwin") {
    return [["chrome", "Google Chrome"], ["edge", "Microsoft Edge"], ["chromium", "Chromium"]]
      .flatMap(([name, app]) => ["/Applications", `${home}/Applications`].map((root) => [name, `${root}/${app}.app/Contents/MacOS/${app}`]));
  }
  return [["chrome", "google-chrome"], ["chromium", "chromium"], ["chromium", "chromium-browser"], ["edge", "microsoft-edge"]]
    .flatMap(([name, file]) => (env.PATH || "").split(delimiter).filter(Boolean).map((root) => [name, join(root, file)]));
}

/** Finds the browser already installed on this computer. */
export function findBrowser({ platform = process.platform, env = process.env, home = homedir(), exists = existsSync } = {}) {
  if (env.DOWNALL4K_BROWSER) return { name: "custom", path: env.DOWNALL4K_BROWSER };
  const found = candidates({ platform, env, home }).find(([, path]) => exists(path));
  return found ? { name: found[0], path: found[1] } : null;
}

function requireBrowser() {
  const browser = findBrowser();
  if (!browser) throw new Error(BROWSER_NOT_FOUND);
  return browser;
}

// Chrome and Edge cannot share one profile folder.
const profileFolder = (profile, browser) => join(profile, browser.name);

export async function openContext(profile, { headless }) {
  const browser = requireBrowser();
  return chromium.launchPersistentContext(profileFolder(profile, browser), {
    executablePath: browser.path,
    headless,
    // By default Playwright swaps the system keychain for a fake one, which would make the
    // cookies saved during a normal sign-in unreadable on macOS and Linux.
    ignoreDefaultArgs: ["--use-mock-keychain", "--password-store=basic"],
  });
}

/** Opens an ordinary browser window, without automation, and waits until the user closes it. */
export async function openForSignIn(profile, onOpen) {
  const browser = requireBrowser();
  const folder = profileFolder(profile, browser);
  await mkdir(folder, { recursive: true });
  const child = spawn(browser.path, [`--user-data-dir=${folder}`, "--no-first-run", "--no-default-browser-check", "about:blank"], { stdio: "ignore" });
  await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("spawn", onOpen);
    child.once("exit", resolve);
  });
}
