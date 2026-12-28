// Command-line helper started by DownAll4K. Results are printed as one DA4K_CAPTURE line.
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { openContext, openForSignIn } from "./browser.mjs";
import { saveCookies } from "./cookies.mjs";
import { DouyinPage, loadMore } from "./douyin.mjs";

const RELOADS = 1;
const SITE_REFUSED = "APP_SITE_REFUSED";

const log = (message) => console.error(message);

async function readPage(page, url, { quality, clock, headless }) {
  const douyin = new DouyinPage(url);
  const onResponse = async (response) => {
    try {
      if (douyin.wants(response.url())) {
        if (response.ok()) douyin.accept(await response.json(), quality, clock.now());
        else douyin.refusedAt = clock.now();
        return;
      }
      const type = (response.headers()["content-type"] || "").toLowerCase();
      if (type.includes("flv") || type.includes("mpegurl")) douyin.acceptStream(response.url(), type.split(";")[0], clock.now());
    } catch {
      // A refused or cancelled response carries no data; the page may still send another one.
    }
  };
  // The data often arrives long before a slow page finishes loading, so only wait for it to start.
  let reloads = 0;
  const open = (address) => page.goto(address, { waitUntil: "commit", timeout: 60_000 }).catch((error) => log(`Navigation warning: ${error.message.split("\n")[0]}`));
  page.on("response", onResponse);
  try {
    await open(douyin.address);
    if (douyin.type === "short") {
      douyin.follow(page.url());
      if (douyin.target.awemeId && !page.url().includes(`www.douyin.com/video/${douyin.target.awemeId}`)) await open(douyin.address);
    }
    const deadline = clock.now() + douyin.waitMs;
    let nextLoad = clock.now() + 1_000;
    while (clock.now() < deadline && !douyin.finished(clock.now())) {
      if (douyin.refused(clock.now())) {
        // On a first visit the page can ask before Douyin has given this browser its visitor id.
        if (reloads++ < RELOADS) {
          douyin.refusedAt = null;
          await page.reload({ waitUntil: "commit", timeout: 60_000 }).catch(() => undefined);
        } else if (headless) {
          break;
        }
      }
      if (douyin.isListing && clock.now() >= nextLoad) {
        nextLoad = clock.now() + 1_500;
        // Douyin covers the list with its sign-in dialog for visitors; keep what was already read.
        await loadMore(page, douyin.type).catch(() => undefined);
      }
      await page.waitForTimeout(250);
    }
    douyin.useStreamWithoutDetails(await page.title().catch(() => ""));
  } finally {
    page.off("response", onResponse);
  }
  if (!douyin.items.size && reloads) log(SITE_REFUSED);
  log(`Read ${douyin.items.size} item(s)${douyin.hasMore ? "; sign in to this profile to list the rest" : ""}.`);
  return [...douyin.items.values()];
}

export async function capture({ urls, profile, cookieStore, quality = "best", launch = openContext, clock = Date }) {
  // Douyin answers a hidden browser with an empty user page, so lists open in a visible window.
  const headless = urls.every((url) => new DouyinPage(url).target.awemeId);
  const read = (hidden) => captureWith(hidden, { urls, profile, cookieStore, quality, launch, clock });
  const items = await read(headless);
  // A visible window also lets the user sign in or answer Douyin's own checks.
  return items.length || !headless ? items : read(false);
}

async function captureWith(headless, { urls, profile, cookieStore, quality, launch, clock }) {
  const context = await launch(profile, { headless });
  try {
    const page = context.pages()[0] || (await context.newPage());
    const items = new Map();
    for (const url of urls) {
      for (const item of await readPage(page, url, { quality, clock, headless })) items.set(item.id, item);
    }
    const userAgent = await page.evaluate(() => navigator.userAgent).catch(() => null);
    await saveCookies(context, cookieStore);
    return [...items.values()].map((item) => ({ ...item, userAgent }));
  } finally {
    await context.close();
  }
}

async function signIn({ profile, cookieStore }) {
  await openForSignIn(profile, () => console.log("DA4K_BROWSER_OPEN"));
  const context = await openContext(profile, { headless: true });
  try {
    log(`Saved ${await saveCookies(context, cookieStore)} cookie(s).`);
  } finally {
    await context.close();
  }
}

async function main() {
  const { values } = parseArgs({
    options: {
      "urls-json": { type: "string" },
      profile: { type: "string" },
      "cookie-store": { type: "string" },
      quality: { type: "string" },
      "login-only": { type: "boolean" },
      "self-test": { type: "boolean" },
    },
  });
  if (values["self-test"]) {
    console.log("DA4K_SELF_TEST:OK");
    return 0;
  }
  const options = { profile: values.profile, cookieStore: values["cookie-store"], quality: values.quality };
  if (!options.profile || !options.cookieStore) throw new Error("--profile and --cookie-store are required");
  if (values["login-only"]) {
    await signIn(options);
    return 0;
  }
  const items = await capture({ ...options, urls: JSON.parse(values["urls-json"] || "[]") });
  if (!items.length) {
    log("Douyin returned no downloadable videos. Sign in to the selected browser profile to refresh its cookies.");
    return 2;
  }
  console.log(`DA4K_CAPTURE:${JSON.stringify(items)}`);
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().then((code) => { process.exitCode = code; }, (error) => {
    log(error.message);
    process.exitCode = 1;
  });
}
