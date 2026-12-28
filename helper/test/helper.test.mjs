import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { findBrowser } from "../browser.mjs";
import { capture } from "../capture-media.mjs";
import { toNetscape } from "../cookies.mjs";
import { DouyinPage, parseDouyinUrl, parsePosts, pickVideo } from "../douyin.mjs";

const VIDEO = "https://www.douyin.com/video/7001";
const DETAIL = "https://www.douyin.com/aweme/v1/web/aweme/detail/?aweme_id=7001";
const POSTS = "https://www.douyin.com/aweme/v1/web/aweme/post/";
const post = (id, secUid = "owner") => ({
  aweme_id: String(id), desc: `Video ${id}`, author: { nickname: "Author", sec_uid: secUid },
  video: { play_addr: { url_list: [`https://v.example.zjcdn.com/${id}`] } },
});

/** Delivers scripted responses when a page is opened, as a real browser does. */
async function run(urls, responses, redirects = {}) {
  const profile = await mkdtemp(join(tmpdir(), "downall4k-test-"));
  const clock = { time: 0, now() { return this.time; } };
  const visited = [];
  const launches = [];
  let handler, current = "about:blank";
  const deliver = async (url) => {
    const scripted = responses[url] || [];
    for (const [address, body, type = "application/json"] of typeof scripted === "function" ? scripted(launches.length, visited.length) : scripted) await handler({ url: () => address, ok: () => body !== 403, json: async () => body, headers: () => ({ "content-type": type }) });
  };
  const page = {
    reload: async () => { visited.push(current); await deliver(current); },
    on: (_, value) => { handler = value; }, off: () => undefined, url: () => current, title: async () => "Live room",
    goto: async (url) => { visited.push(url); current = redirects[url] || url; await deliver(url); },
    evaluate: async () => "Browser UA", waitForTimeout: async () => { clock.time += 1_000; },
    getByText: () => ({ last: () => ({ count: async () => 0 }) }), mouse: { move: async () => undefined, wheel: async () => undefined },
  };
  const context = { pages: () => [page], close: async () => undefined, cookies: async () => [{ domain: ".douyin.com", path: "/", name: "ttwid", value: "v", expires: -1 }] };
  const cookieStore = join(profile, "cookies.txt");
  const items = await capture({ urls, profile, cookieStore, clock, launch: async (_, options) => { launches.push(options.headless); return context; } });
  const cookies = await readFile(cookieStore, "utf8");
  // Windows can keep a just-closed file for a moment longer.
  await rm(profile, { recursive: true, maxRetries: 10, retryDelay: 50 });
  return { items, visited, cookies, launches, elapsed: clock.time };
}

test("reads a video from the response the page receives", async () => {
  const { items, cookies, launches } = await run([VIDEO], { [VIDEO]: [[DETAIL, { aweme_detail: post(7001) }]] });
  assert.deepEqual(items.map((item) => [item.id, item.userAgent, item.playlistIndex]), [["7001", "Browser UA", 1]]);
  assert.match(cookies, /\.douyin\.com\tTRUE\t\/\tFALSE\t0\tttwid\tv/);
  assert.deepEqual(launches, [true]);
});

test("opens lists and short links in a visible window", async () => {
  const user = "https://www.douyin.com/user/owner";
  const { items, launches } = await run([user], { [user]: [[POSTS, { aweme_list: [post(1), post(2, "someone-else")], has_more: 0 }]] });
  assert.deepEqual([items.map((item) => item.id), launches], [["1"], [false]]);
});

test("follows a short link to the canonical video page", async () => {
  const short = "https://v.douyin.com/abc/";
  const { items, visited } = await run([short], { [VIDEO]: [[DETAIL, { aweme_detail: post(7001) }]] }, { [short]: "https://www.iesdouyin.com/share/video/7001/" });
  assert.deepEqual([items.length, visited], [1, [short, VIDEO]]);
});

test("returns nothing, and stops, when a page has no video", async () => {
  const { items, launches } = await run([VIDEO], {});
  assert.deepEqual([items, launches], [[], [true, false]]);
});

test("reloads the page when Douyin refuses a first visit", async () => {
  const { items, launches, visited } = await run([VIDEO], { [VIDEO]: (_, visit) => (visit === 1 ? [[DETAIL, 403]] : [[DETAIL, { aweme_detail: post(7001) }]]) });
  assert.deepEqual([items.length, launches, visited.length], [1, [true], 2]);
});

test("opens a visible window when a hidden browser keeps being refused", async () => {
  const { items, launches, elapsed } = await run([VIDEO], { [VIDEO]: (launch) => (launch === 1 ? [[DETAIL, 403]] : [[DETAIL, { aweme_detail: post(7001) }]]) });
  assert.deepEqual([items.length, launches], [1, [true, false]]);
  assert.ok(elapsed < 20_000, `waited ${elapsed} ms`);
});

test("keeps the playing stream when live details never arrive", async () => {
  const live = "https://live.douyin.com/123";
  const { items } = await run([live], { [live]: [["https://pull.example/a.flv", null, "video/x-flv"]] });
  assert.deepEqual([items[0].id, items[0].title, items[0].url], ["123", "Live room", "https://pull.example/a.flv"]);
});

test("a list ends when it is complete or nothing new arrives", () => {
  const page = new DouyinPage("https://www.douyin.com/user/owner");
  page.accept({ aweme_list: [post(1)], has_more: 1 }, "best", 10_000);
  assert.deepEqual([page.finished(17_000), page.finished(18_000)], [false, true]);
  page.accept({ aweme_list: [post(2)], has_more: 0 }, "best", 11_000);
  assert.equal(page.finished(11_000), true);
});

test("recognises links by host, not by path", () => {
  assert.equal(parseDouyinUrl("https://www.tiktok.com/@name/video/7001"), null);
  assert.equal(parseDouyinUrl("https://notdouyin.com/video/7001"), null);
  assert.equal(parseDouyinUrl("https://www.douyin.com/user/x?modal_id=77").awemeId, "77");
  assert.equal(parseDouyinUrl("https://www.douyin.com/collection/55").type, "collection");
});

test("chooses quality by the short side and prefers H.264", () => {
  const rate = (width, height, bitrate, h265) => ({ format: "mp4", bit_rate: bitrate, is_h265: h265, play_addr: { width, height, url_list: [`https://cdn/${width}x${height}-${h265 ? "h265" : "h264"}`] } });
  const video = { bit_rate: [rate(1080, 1920, 900, true), rate(1080, 1920, 800, false), rate(720, 1280, 500, false)] };
  assert.equal(pickVideo(video, "720p").url, "https://cdn/720x1280-h264");
  assert.equal(pickVideo(video, "best").url, "https://cdn/1080x1920-h264");
});

test("skips image galleries and keeps mirrors with watermarked links last", () => {
  const gallery = { ...post(1), images: [{}] };
  const item = post(2);
  item.video.play_addr.url_list = ["https://a/playwm/x", "https://www.douyin.com/aweme/v1/play/?id=1", "https://cdn/x"];
  const [parsed] = parsePosts({ aweme_list: [gallery, item] }, "best");
  assert.deepEqual([parsed.id, parsed.url, parsed.fallbackUrls], ["2", "https://cdn/x", ["https://a/playwm/x", "https://www.douyin.com/aweme/v1/play/?id=1"]]);
});

test("saves every site except sign-in providers", () => {
  const cookie = (domain) => ({ domain, path: "/", name: "sid", value: "a\tb", expires: 5.9 });
  const { text, count } = toNetscape([".youtube.com", ".facebook.com", ".notgoogle.com", ".google.com", "accounts.google.com.vn", "login.live.com"].map(cookie));
  assert.equal(count, 3);
  assert.doesNotMatch(text, /\t(?:.*\.)?google\.com|live\.com|a\tb/);
});

test("finds the installed browser on Windows and macOS", () => {
  const edge = "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe";
  const windows = { platform: "win32", home: "", env: { PROGRAMFILES: "C:\\Program Files", "PROGRAMFILES(X86)": "C:\\Program Files (x86)" } };
  assert.deepEqual(findBrowser({ ...windows, exists: (path) => path === edge }), { name: "edge", path: edge });
  assert.equal(findBrowser({ ...windows, exists: () => false }), null);
  assert.equal(findBrowser({ platform: "darwin", env: {}, home: "/Users/a", exists: () => true }).path, "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome");
});
