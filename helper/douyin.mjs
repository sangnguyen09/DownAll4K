// Reads the video data that a Douyin page itself receives while the browser has it open.

const WEB_API = "/aweme/v1/web/";
const LIVE_ENDPOINT = "/webcast/room/web/enter/";
const VIDEO_ENDPOINTS = ["/aweme/detail/", "/aweme/post/", "/mix/aweme/", "/series/aweme/", "/music/aweme/"];
// Pages that list many videos, and the responses that belong to that list.
const LISTING_ENDPOINTS = {
  user: ["/aweme/post/"],
  collection: ["/mix/aweme/", "/series/aweme/", "/aweme/detail/"],
  music: ["/music/aweme/"],
};
export const ITEM_LIMIT = 200;
const PAGE_WAIT_MS = 45_000;
const LISTING_WAIT_MS = 120_000;
const LISTING_IDLE_MS = 8_000;
const REFUSED_WAIT_MS = 3_000;
const LOAD_MORE_TEXT = /加载更多|load more/i;

export function isDomain(host, roots) {
  const name = String(host || "").toLowerCase().replace(/^\.+/, "");
  return roots.some((root) => name === root || name.endsWith(`.${root}`));
}

function toUrl(value) {
  try { return new URL(value); } catch { return null; }
}

export function parseDouyinUrl(value) {
  const url = toUrl(value);
  const host = url?.hostname.toLowerCase();
  if (!url || !isDomain(host, ["douyin.com", "iesdouyin.com"])) return null;
  if (["v.douyin.com", "v.iesdouyin.com", "iesdouyin.com"].includes(host)) return { type: "short" };
  const modal = url.searchParams.get("modal_id");
  if (/^\d+$/.test(modal || "")) return { type: "video", awemeId: modal };
  const match = (pattern) => url.pathname.match(pattern)?.[1];
  let id;
  if ((id = match(/\/(?:video|note|gallery|slides)\/(\d+)(?:\/|$)/))) return { type: "video", awemeId: id };
  if ((id = match(/\/user\/([\w-]+)(?:\/|$)/))) return { type: "user", secUid: id };
  if ((id = match(/\/(?:collection|mix)\/(\d+)(?:\/|$)/))) return { type: "collection" };
  if ((id = match(/\/music\/(\d+)(?:\/|$)/))) return { type: "music" };
  if (host === "live.douyin.com" && (id = match(/^\/(\d+)(?:\/|$)/))) return { type: "live", roomId: id };
  if ((id = match(/\/(?:follow\/)?live\/(\d+)(?:\/|$)/))) return { type: "live", roomId: id };
  return { type: "other" };
}

const httpUrls = (resource) =>
  [...new Set((resource?.url_list || []).filter((url) => typeof url === "string" && url.startsWith("http")))];
const firstUrl = (resource) => httpUrls(resource)[0] ?? null;

/** Direct CDN links first, then the redirecting play link, and watermarked copies last. */
function orderedUrls(resource) {
  const rank = (url) => (url.includes("douyin.com/aweme/v1/play") ? 2 : 0) + (url.includes("watermark=1") || url.includes("playwm") ? 1 : 0);
  return httpUrls(resource).sort((left, right) => rank(left) - rank(right));
}

/** Sorts by the listed keys in turn; every key is a number and the smallest wins. */
function best(items, keys) {
  return [...items].sort((left, right) => {
    const [a, b] = [keys(left), keys(right)];
    const index = a.findIndex((value, position) => value !== b[position]);
    return index < 0 ? 0 : a[index] - b[index];
  })[0];
}

export function pickVideo(video, quality = "best") {
  const candidates = (video?.bit_rate || [])
    .filter((item) => String(item?.format || "").toLowerCase() === "mp4")
    .map((item) => {
      const { width = 0, height = 0, data_size: size = 0 } = item.play_addr || {};
      return {
        urls: orderedUrls(item.play_addr),
        side: Math.min(width, height),
        pixels: width * height,
        bitrate: Number(item.bit_rate) || 0,
        h265: item.is_h265 || item.is_bytevc1 ? 1 : 0,
        size,
      };
    })
    .filter((item) => item.urls.length);
  if (candidates.length) {
    const target = Number(/^(\d+)p$/.exec(String(quality))?.[1]);
    const chosen = target
      ? best(candidates, (item) => [Math.abs(item.side - target), item.h265, -item.bitrate, -item.pixels])
      : best(candidates, (item) => [-item.pixels, item.h265, -item.bitrate]);
    return { url: chosen.urls[0], fallbackUrls: chosen.urls.slice(1), contentLength: chosen.size || null };
  }
  for (const key of ["play_addr_h264", "play_addr", "download_addr"]) {
    const urls = orderedUrls(video?.[key]);
    if (urls.length) return { url: urls[0], fallbackUrls: urls.slice(1), contentLength: Number(video[key].data_size) || null };
  }
  return null;
}

/** Finds every video post anywhere in a response; image galleries are not videos. */
function collectPosts(value, found = new Map()) {
  if (Array.isArray(value)) value.forEach((item) => collectPosts(item, found));
  else if (value && typeof value === "object") {
    const id = String(value.aweme_id || value.group_id || "").trim();
    const gallery = value.images?.length || value.image_post_info?.images?.length;
    if (id && value.video && typeof value.video === "object" && !gallery) found.set(id, value);
    else Object.values(value).forEach((item) => collectPosts(item, found));
  }
  return found;
}

export function parsePosts(payload, quality) {
  const items = [];
  for (const [id, post] of collectPosts(payload)) {
    const media = pickVideo(post.video, quality);
    if (!media) continue;
    const title = String(post.desc || "").trim() || `Douyin ${id}`;
    const created = Number(post.create_time) || 0;
    const duration = post.duration ?? post.video.duration;
    items.push({
      ...media,
      id,
      title,
      description: title,
      contentType: "video/mp4",
      status: 200,
      uploader: post.author?.nickname ?? null,
      uploaderId: post.author?.sec_uid || post.author?.uid || null,
      thumbnail: ["cover", "origin_cover", "dynamic_cover"].map((key) => firstUrl(post.video[key])).find(Boolean) ?? null,
      duration: duration == null ? null : Number(duration) / 1000,
      uploadDate: created ? new Date(created * 1000).toISOString().slice(0, 10).replaceAll("-", "") : null,
      extractor: "Douyin",
      viewCount: Number(post.statistics?.play_count) || 0,
      webpageUrl: post.share_url || `https://www.douyin.com/video/${id}`,
    });
  }
  return items;
}

const STREAM_QUALITIES = ["SD2", "SD", "SD1", "HD", "HD1", "FULL_HD", "FULL_HD1", "ORIGIN"];

function liveItem(id, url, contentType, title, webpageUrl, extra = {}) {
  return {
    url, contentType, id: String(id), title: title || `Douyin Live ${id}`, status: 200, contentLength: null,
    fallbackUrls: [], extractor: "Douyin Live", viewCount: 0, webpageUrl, ...extra,
  };
}

export function parseLive(payload, roomId, webpageUrl) {
  const data = payload?.data;
  const room = Array.isArray(data?.data) ? data.data[0] : data?.room;
  const stream = room?.stream_url;
  const pick = (map) => map && typeof map === "object" && best(Object.entries(map), ([name]) => [-STREAM_QUALITIES.indexOf(name.toUpperCase())])?.[1];
  const flv = pick(stream?.flv_pull_url);
  const url = flv || pick(stream?.hls_pull_url_map) || stream?.hls_pull_url;
  if (typeof url !== "string" || !url.startsWith("http")) return [];
  const owner = room.owner || data.user || {};
  return [liveItem(room.id_str || roomId, url, flv ? "video/x-flv" : "application/x-mpegURL", room.title, webpageUrl, {
    uploader: owner.nickname ?? null,
    uploaderId: owner.sec_uid || owner.id_str || null,
    thumbnail: firstUrl(room.cover),
    viewCount: Number(room.user_count) || 0,
  })];
}

export class DouyinPage {
  items = new Map();
  hasMore = null;
  lastNew = 0;
  stream = null;
  refusedAt = null;

  constructor(url) { this.follow(url); }

  /** Identifies the page; called again once a short link has redirected. */
  follow(url) {
    this.url = url;
    this.target = parseDouyinUrl(url) || { type: "other" };
  }

  get type() { return this.target.type; }
  get isListing() { return this.type in LISTING_ENDPOINTS; }
  get waitMs() { return this.isListing ? LISTING_WAIT_MS : PAGE_WAIT_MS; }
  get address() { return this.target.awemeId ? `https://www.douyin.com/video/${this.target.awemeId}` : this.url; }

  wants(url) {
    const path = toUrl(url)?.pathname || "";
    if (this.type === "live") return path.includes(LIVE_ENDPOINT);
    return path.includes(WEB_API) && (LISTING_ENDPOINTS[this.type] || VIDEO_ENDPOINTS).some((part) => path.includes(part));
  }

  accept(payload, quality, now) {
    const items = this.type === "live" ? parseLive(payload, this.target.roomId, this.url) : parsePosts(payload, quality);
    for (const item of items) {
      if (this.target.awemeId && item.id !== this.target.awemeId) continue;
      if (this.target.secUid && item.uploaderId !== this.target.secUid) continue;
      if (this.items.has(item.id) || this.items.size >= ITEM_LIMIT) continue;
      this.items.set(item.id, { ...item, playlistIndex: this.items.size + 1 });
      this.lastNew = now;
    }
    const hasMore = payload?.has_more ?? payload?.data?.has_more;
    if (this.isListing && hasMore != null) this.hasMore = Boolean(hasMore);
  }

  acceptStream(url, contentType, now) {
    if (this.type === "live") this.stream ??= { url, contentType, now };
  }

  /** True once Douyin refused the page's own request and nothing else followed. */
  refused(now) {
    return !this.items.size && this.refusedAt != null && now - this.refusedAt >= REFUSED_WAIT_MS;
  }

  finished(now) {
    if (this.isListing) {
      return this.items.size > 0 && (this.hasMore === false || this.items.size >= ITEM_LIMIT || now - this.lastNew >= LISTING_IDLE_MS);
    }
    if (this.items.size) return now - this.lastNew >= 1_500;
    return Boolean(this.stream) && now - this.stream.now >= 3_000;
  }

  /** Some live rooms play before their details arrive; keep the stream the page is playing. */
  useStreamWithoutDetails(title) {
    if (this.items.size || !this.stream) return;
    const { roomId } = this.target;
    this.items.set(roomId, { ...liveItem(roomId, this.stream.url, this.stream.contentType, title, this.url), playlistIndex: 1 });
  }
}

export async function loadMore(page, type) {
  if (type === "collection") {
    // A collection opens on its first video, and its episode list grows through a button.
    const button = page.getByText(LOAD_MORE_TEXT).last();
    if (await button.count()) await button.click({ timeout: 1_000 });
    return;
  }
  const [width, height] = await page.evaluate(() => [window.innerWidth, window.innerHeight]);
  await page.mouse.move(width / 2, height * 0.6);
  await page.mouse.wheel(0, 2_400);
}
