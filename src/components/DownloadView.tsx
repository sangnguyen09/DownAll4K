import { useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { CalendarDays, Eye, FolderOpen, Image, LoaderCircle, Plus, RefreshCcw, Save, Search, Trash2, Video } from "lucide-react";
import { api } from "../lib/api";
import { publicErrorMessage } from "../lib/publicErrors";
import type { BrowserProfile, CapturedMedia, DownloadOptions, DownloadPreset, EnqueueRequest, Settings, SourceItem, SourcePage } from "../types";

type Props = { t: Record<string, string>; settings: Settings; onQueued: () => void };
const namingPresets = [
  ["{title}", "titleOnly"], ["{sequence}", "numberOnly"], ["{sequence}-{title}", "numberTitle"],
  ["{title}-{id}", "titleId"], ["{uploader}-{title}", "uploaderTitle"], ["{date}-{title}", "dateTitle"],
] as const;
const activePresetKey = "downall4k.activeDownloadPresetId";
const captureProfileKey = "downall4k.captureProfileId";

function defaultOptions(settings: Settings): DownloadOptions {
  return {
    outputDir: settings.defaultOutputDir, quality: "best", audioOnly: false, audioBitrate: 192,
    downloadSubtitles: false, subtitleLanguages: [], subtitleFormat: "srt", embedSubtitles: false, downloadThumbnail: false, namingTemplate: "{title}", sequence: 1,
    translateTo: null, trimStart: 0, trimEnd: 0, normalize: false, renderDevice: "auto", crf: 22, removeOriginal: false,
    split: { enabled: false, minSeconds: 600, maxSeconds: 1140, overlapSeconds: 3, suffix: "P" },
    auth: {},
  };
}

function mergePresetOptions(settings: Settings, preset: DownloadOptions): DownloadOptions {
  const defaults = defaultOptions(settings);
  return {
    ...defaults,
    ...preset,
    outputDir: preset.outputDir || defaults.outputDir,
    split: { ...defaults.split, ...preset.split },
    auth: { ...defaults.auth, ...preset.auth },
  };
}

function formatDuration(seconds?: number) {
  if (!seconds) return "—";
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const remaining = Math.floor(seconds % 60);
  return hours ? `${hours}:${String(minutes).padStart(2, "0")}:${String(remaining).padStart(2, "0")}` : `${minutes}:${String(remaining).padStart(2, "0")}`;
}

function formatDate(value?: string) {
  if (!value || value.length !== 8) return value || "—";
  return `${value.slice(6, 8)}/${value.slice(4, 6)}/${value.slice(0, 4)}`;
}

function formatCount(value?: number) {
  if (value == null) return "—";
  return new Intl.NumberFormat(undefined, { notation: value >= 10_000 ? "compact" : "standard", maximumFractionDigits: 1 }).format(value);
}

function isDouyinInput(value: string) {
  return /(?:douyin\.com|iesdouyin\.com|webcast\.amemv\.com)/i.test(value);
}

function mergeSourcePages(current: SourcePage | null, incoming: SourcePage): SourcePage {
  if (!current) return incoming;
  const known = new Set(current.items.map((item) => item.id));
  return {
    ...incoming,
    title: current.title,
    pageSize: Math.max(current.pageSize, incoming.pageSize),
    items: [...current.items, ...incoming.items.filter((item) => !known.has(item.id))],
  };
}

function MediaThumbnail({ item }: { item: SourceItem }) {
  const [failed, setFailed] = useState(false);

  if (!item.thumbnail || failed) {
    return <div className="table-thumbnail placeholder" title={item.title}><Image /><span>{formatDuration(item.duration)}</span></div>;
  }

  return <div className="table-thumbnail">
    <img src={item.thumbnail} alt={item.title} loading="lazy" onError={() => setFailed(true)} />
    <span>{formatDuration(item.duration)}</span>
  </div>;
}

export function DownloadView({ t, settings, onQueued }: Props) {
  const [urls, setUrls] = useState("");
  const [source, setSource] = useState<SourcePage | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [filter, setFilter] = useState("");
  const [presets, setPresets] = useState<DownloadPreset[]>([]);
  const [presetId, setPresetId] = useState(() => Number(localStorage.getItem(activePresetKey)) || 0);
  const [presetName, setPresetName] = useState("");
  const [presetError, setPresetError] = useState("");
  const [presetBusy, setPresetBusy] = useState(false);
  const [captureProfileId, setCaptureProfileId] = useState(() => localStorage.getItem(captureProfileKey) || "default");
  const [browserProfiles, setBrowserProfiles] = useState<BrowserProfile[]>([]);
  const [options, setOptions] = useState<DownloadOptions>(() => defaultOptions(settings));

  const patch = <K extends keyof DownloadOptions>(key: K, value: DownloadOptions[K]) => setOptions((current) => ({ ...current, [key]: value }));
  const patchSplit = <K extends keyof DownloadOptions["split"]>(key: K, value: DownloadOptions["split"][K]) => patch("split", { ...options.split, [key]: value });
  const visible = useMemo(() => source?.items.filter((item) => `${item.title} ${item.uploader || ""} ${item.id}`.toLowerCase().includes(filter.toLowerCase())) || [], [source, filter]);
  const presetValue = namingPresets.some(([value]) => value === options.namingTemplate) ? options.namingTemplate : "custom";
  const allVisibleSelected = visible.length > 0 && visible.every((item) => selected.has(item.id));

  useEffect(() => {
    api.presets().then((items) => {
      setPresets(items);
      const activeId = Number(localStorage.getItem(activePresetKey)) || 0;
      const active = items.find((item) => item.id === activeId);
      if (active) {
        setPresetId(active.id);
        setPresetName(active.name);
        setOptions(mergePresetOptions(settings, active.options));
      } else if (activeId) {
        localStorage.removeItem(activePresetKey);
        setPresetId(0);
      }
    }).catch((reason) => setPresetError(publicErrorMessage(reason, settings.language, "preset")));
  }, []);
  useEffect(() => { api.browserProfiles().then(setBrowserProfiles).catch((reason) => setError(publicErrorMessage(reason, settings.language, "browser"))); }, []);

  function applyPreset(id: number) {
    setPresetId(id);
    const preset = presets.find((item) => item.id === id);
    if (!preset) {
      localStorage.removeItem(activePresetKey);
      setPresetName("");
      return;
    }
    localStorage.setItem(activePresetKey, String(id));
    setPresetName(preset.name);
    setOptions(mergePresetOptions(settings, preset.options));
  }

  async function createPreset() {
    setPresetBusy(true); setPresetError("");
    try {
      const preset = await api.createPreset(presetName.trim(), options);
      setPresets((current) => [...current, preset].sort((left, right) => left.name.localeCompare(right.name)));
      setPresetId(preset.id);
      localStorage.setItem(activePresetKey, String(preset.id));
    } catch (reason) { setPresetError(publicErrorMessage(reason, settings.language, "preset")); } finally { setPresetBusy(false); }
  }

  async function updatePreset() {
    if (!presetId) return;
    setPresetBusy(true); setPresetError("");
    try {
      const preset = await api.updatePreset(presetId, presetName.trim(), options);
      setPresets((current) => current.map((item) => item.id === preset.id ? preset : item).sort((left, right) => left.name.localeCompare(right.name)));
      localStorage.setItem(activePresetKey, String(preset.id));
    } catch (reason) { setPresetError(publicErrorMessage(reason, settings.language, "preset")); } finally { setPresetBusy(false); }
  }

  async function deletePreset() {
    if (!presetId || !window.confirm(t.deletePresetConfirm)) return;
    setPresetBusy(true); setPresetError("");
    try {
      await api.deletePreset(presetId);
      setPresets((current) => current.filter((item) => item.id !== presetId));
      setPresetId(0); setPresetName("");
      localStorage.removeItem(activePresetKey);
    } catch (reason) { setPresetError(publicErrorMessage(reason, settings.language, "preset")); } finally { setPresetBusy(false); }
  }

  async function analyze() {
    setBusy(true); setError("");
    try {
      const first = urls.split(/\r?\n/).map((value) => value.trim()).filter(Boolean)[0];
      if (!first) {
        setError(t.enterUrl);
        return;
      }
      const auth = { ...options.auth, profileId: captureProfileId };
      if (isDouyinInput(urls)) {
        const media = await api.captureMedia(urls.trim(), options.quality, captureProfileId);
        applyCapturedMedia(media);
        if (!media.length) setError(t.noMediaCaptured);
        return;
      }
      const value = await api.inspectSource(first, 1, 200, auth);
      setSource((current) => mergeSourcePages(current, value));
      setSelected((current) => new Set([...current, ...value.items.map((item) => item.id)]));
    } catch (reason) { setError(publicErrorMessage(reason, settings.language, isDouyinInput(urls) ? "capture" : "source")); } finally { setBusy(false); }
  }

  function applyCapturedMedia(media: CapturedMedia[]) {
    const sourceItems: SourceItem[] = media.filter((item) => item.id && item.title).map((item, index) => ({
        id: item.id!,
        url: item.url,
        title: item.title!,
        uploader: item.uploader,
        uploaderId: item.uploaderId,
        thumbnail: item.thumbnail,
        duration: item.duration,
        uploadDate: item.uploadDate,
        extractor: item.extractor,
        viewCount: item.viewCount,
        playlistIndex: item.playlistIndex || index + 1,
        availability: "public",
        description: item.description,
        fallbackUrls: item.fallbackUrls,
        userAgent: item.userAgent,
    }));
    if (sourceItems.length) {
      const capturedSource: SourcePage = {
        title: sourceItems[0].uploader ? `Douyin · ${sourceItems[0].uploader}` : "Douyin",
        sourceType: "collection",
        page: 1,
        pageSize: sourceItems.length,
        hasMore: false,
        items: sourceItems,
      };
      setSource((current) => mergeSourcePages(current, capturedSource));
      setSelected((current) => new Set([...current, ...sourceItems.map((item) => item.id)]));
    }
  }

  async function loadMore() {
    if (!source) return;
    setBusy(true);
    try {
      const value = await api.inspectSource(urls.split(/\r?\n/)[0], source.page + 1, source.pageSize, { ...options.auth, profileId: captureProfileId });
      setSource((current) => mergeSourcePages(current, value));
      setSelected((current) => new Set([...current, ...value.items.map((item) => item.id)]));
    } catch (reason) { setError(publicErrorMessage(reason, settings.language, "source")); } finally { setBusy(false); }
  }

  async function chooseFolder() {
    const value = await open({ directory: true, multiple: false, defaultPath: options.outputDir });
    if (typeof value === "string") patch("outputDir", value);
  }

  async function enqueue() {
    setBusy(true); setError("");
    try {
      if (options.split.enabled && options.split.minSeconds > options.split.maxSeconds) {
        setError(t.splitRangeError);
        return;
      }
      const requests: EnqueueRequest[] = source
        ? source.items.filter((item) => selected.has(item.id)).map((item, index) => ({ url: item.url, sourceId: item.id, title: item.title, uploader: item.uploader, extractor: item.extractor, options: { ...options, auth: { ...options.auth, profileId: captureProfileId }, sequence: (options.sequence || 1) + index, sourceFallbackUrls: item.fallbackUrls || [], sourceUserAgent: item.userAgent || null } }))
        : urls.split(/\r?\n/).map((value) => value.trim()).filter(Boolean).map((url, index) => ({ url, options: { ...options, auth: { ...options.auth, profileId: captureProfileId }, sequence: (options.sequence || 1) + index } }));
      if (!requests.length) {
        setError(t.noMedia);
        return;
      }
      await api.enqueue(requests);
      const nextOptions = { ...options, sequence: (options.sequence || 1) + requests.length };
      setOptions(nextOptions);
      if (presetId) {
        const activePreset = presets.find((item) => item.id === presetId);
        const name = presetName.trim() || activePreset?.name;
        if (name) {
          try {
            const preset = await api.updatePreset(presetId, name, nextOptions);
            setPresets((current) => current.map((item) => item.id === preset.id ? preset : item).sort((left, right) => left.name.localeCompare(right.name)));
          } catch (reason) {
            setPresetError(publicErrorMessage(reason, settings.language, "preset"));
          }
        }
      }
      if (source) {
        const queuedIds = new Set(source.items.map((item) => item.id));
        const remainingItems = source.items.filter((item) => !queuedIds.has(item.id));
        setSource(remainingItems.length ? { ...source, items: remainingItems } : null);
        setSelected((current) => new Set([...current].filter((id) => !queuedIds.has(id))));
        if (!remainingItems.length) setUrls("");
      } else {
        setUrls("");
      }
      onQueued();
    } catch (reason) { setError(publicErrorMessage(reason, settings.language, "job")); } finally { setBusy(false); }
  }

  function toggle(item: SourceItem) {
    setSelected((current) => { const next = new Set(current); next.has(item.id) ? next.delete(item.id) : next.add(item.id); return next; });
  }

  function toggleVisible() {
    setSelected((current) => {
      const next = new Set(current);
      visible.forEach((item) => allVisibleSelected ? next.delete(item.id) : next.add(item.id));
      return next;
    });
  }

  return <div className="download-workspace">
    <section className="card source-toolbar">
      <div className="source-toolbar-copy"><span className="eyebrow">01 · SOURCE</span><h2>{t.source}</h2><p>{t.sourceHint}</p></div>
      <textarea value={urls} onChange={(event) => setUrls(event.target.value)} placeholder="https://youtube.com/watch?v=...&#10;https://youtube.com/@channel/videos" />
      <div className="source-actions">
        <div className="capture-settings">
          <label className="capture-profile"><span>{t.browserProfile}</span><select value={captureProfileId} onChange={(event) => { setCaptureProfileId(event.target.value); localStorage.setItem(captureProfileKey, event.target.value); }}>{browserProfiles.map((profile) => <option value={profile.id} key={profile.id}>{profile.name}{profile.hasCookies ? " · cookies" : ""}</option>)}</select></label>
        </div>
        <div className="capture-buttons"><button className="primary analyze-button" onClick={analyze} disabled={busy}>{busy ? <LoaderCircle className="spin" /> : <Search />}<span>{t.analyze}</span></button></div>
      </div>
      {error && <div className="error-box source-error">{error}</div>}
    </section>

    <section className="card compact-options">
      <div className="compact-options-head"><div><span className="eyebrow">02 · OPTIONS</span><h2>{t.advanced}</h2></div><span>{t.advancedHint}</span></div>
      <div className="preset-toolbar">
        <label><span>{t.preset}</span><select value={presetId} onChange={(event) => applyPreset(Number(event.target.value))}><option value={0}>{t.noPreset}</option>{presets.map((preset) => <option value={preset.id} key={preset.id}>{preset.name}</option>)}</select></label>
        <label className="preset-name"><span>{t.presetName}</span><input value={presetName} onChange={(event) => setPresetName(event.target.value)} placeholder={t.presetNamePlaceholder} /></label>
        <button className="ghost icon-text" onClick={() => applyPreset(presetId)} disabled={presetBusy || !presetId} title={t.applyPreset}><RefreshCcw />{t.applyPreset}</button>
        <button className="ghost icon-text" onClick={createPreset} disabled={presetBusy || !presetName.trim()} title={t.createPreset}><Plus />{t.createPreset}</button>
        <button className="ghost icon-text" onClick={updatePreset} disabled={presetBusy || !presetId || !presetName.trim()} title={t.savePreset}><Save />{t.savePreset}</button>
        <button className="ghost danger-icon" onClick={deletePreset} disabled={presetBusy || !presetId} title={t.deletePreset}><Trash2 /></button>
        {presetError && <span className="preset-error">{presetError}</span>}
      </div>
      <div className="options-columns">
        <div className="option-group"><h3>{t.downloadOptions}</h3><div className="form-grid compact-grid">
          <label>{t.quality}<select value={options.quality} onChange={(event) => patch("quality", event.target.value)}><option value="best">Best</option><option>2160p</option><option>1440p</option><option>1080p</option><option>720p</option></select></label>
          <label>{t.translate}<select value={options.translateTo || ""} onChange={(event) => patch("translateTo", event.target.value || null)}><option value="">Off</option><option value="vi">Tiếng Việt</option><option value="en">English</option><option value="ja">日本語</option><option value="ko">한국어</option></select></label>
          <label className="wide-field">{t.output}<div className="input-action"><input value={options.outputDir} readOnly title={options.outputDir} /><button type="button" onClick={chooseFolder} title={t.browse} aria-label={t.browse}><FolderOpen /></button></div></label>
          <label className="check"><input type="checkbox" checked={options.audioOnly} onChange={(event) => patch("audioOnly", event.target.checked)} />{t.audioOnly}</label>
          <label>{t.formatSelector}<input value={options.advancedFormat || ""} onChange={(event) => patch("advancedFormat", event.target.value || null)} placeholder="bestvideo+bestaudio/best" /></label>
        </div></div>

        <div className="option-group"><h3>{t.naming}</h3><div className="form-grid compact-grid">
          <label>{t.namingPreset}<select value={presetValue} onChange={(event) => event.target.value !== "custom" && patch("namingTemplate", event.target.value)}>{namingPresets.map(([value, label]) => <option value={value} key={value}>{t[label]}</option>)}<option value="custom">{t.customTemplate}</option></select></label>
          <label>{t.startNumber}<input type="number" min="1" value={options.sequence || 1} onChange={(event) => patch("sequence", Math.max(1, Number(event.target.value)))} /></label>
          <label className="wide-field">{t.namingTemplate}<input value={options.namingTemplate} onChange={(event) => patch("namingTemplate", event.target.value)} /><small>{t.namingTokens}</small></label>
          <label className="check"><input type="checkbox" checked={options.downloadSubtitles} onChange={(event) => setOptions((current) => ({ ...current, downloadSubtitles: event.target.checked, embedSubtitles: event.target.checked ? current.embedSubtitles : false }))} />{t.downloadSubtitles}</label>
          <label className="check"><input type="checkbox" checked={options.downloadThumbnail} onChange={(event) => patch("downloadThumbnail", event.target.checked)} />{t.downloadThumbnail}</label>
          <label className="wide-field">{t.subtitleLanguages}<input disabled={!options.downloadSubtitles} value={options.subtitleLanguages.join(",")} onChange={(event) => patch("subtitleLanguages", event.target.value.split(",").map((value) => value.trim()).filter(Boolean))} placeholder={t.subtitleLanguagesPlaceholder} /><small>{t.subtitleLanguagesHint}</small></label>
        </div></div>

        <div className="option-group"><h3>{t.processing}</h3><div className="form-grid compact-grid">
          <label>{t.trimStart}<input type="number" min="0" value={options.trimStart} onChange={(event) => patch("trimStart", Number(event.target.value))} /></label>
          <label>{t.trimEnd}<input type="number" min="0" value={options.trimEnd} onChange={(event) => patch("trimEnd", Number(event.target.value))} /></label>
          <label className="check"><input type="checkbox" checked={options.normalize} onChange={(event) => patch("normalize", event.target.checked)} />{t.normalize}</label>
          <label>{t.renderDevice}<select value={options.renderDevice} onChange={(event) => patch("renderDevice", event.target.value as DownloadOptions["renderDevice"])}><option value="auto">{t.renderAuto}</option><option value="gpu">{t.renderGpu}</option><option value="cpu">{t.renderCpu}</option></select></label>
          <label>{t.crf}<input type="number" min="0" max="51" value={options.crf} onChange={(event) => patch("crf", Math.min(51, Math.max(0, Number(event.target.value))))} /></label>
          <label className="check"><input type="checkbox" disabled={!options.downloadSubtitles} checked={options.embedSubtitles} onChange={(event) => patch("embedSubtitles", event.target.checked)} />{t.embedSubtitles}</label>
          <label className="check"><input type="checkbox" checked={options.split.enabled} onChange={(event) => patchSplit("enabled", event.target.checked)} />{t.split}</label>
          {options.split.enabled && <><label>{t.minMinutes}<input type="number" min="1" value={Math.round(options.split.minSeconds / 60)} onChange={(event) => patchSplit("minSeconds", Number(event.target.value) * 60)} /></label><label>{t.maxMinutes}<input type="number" min="1" value={Math.round(options.split.maxSeconds / 60)} onChange={(event) => patchSplit("maxSeconds", Number(event.target.value) * 60)} /></label><label>{t.overlapSeconds}<input type="number" min="0" value={options.split.overlapSeconds} onChange={(event) => patchSplit("overlapSeconds", Number(event.target.value))} /></label><label>{t.partSuffix}<input value={options.split.suffix} onChange={(event) => patchSplit("suffix", event.target.value)} /></label></>}
        </div></div>
      </div>
    </section>

    <section className="card source-table-card">
      <div className="table-toolbar">
        <div><span className="eyebrow">03 · MEDIA</span><h2>{source?.title || t.mediaList}</h2><p>{source ? `${source.items.length} ${t.items} · ${selected.size} ${t.selected}` : t.analyzeToList}</p></div>
        <div className="table-actions"><div className="search"><Search /><input value={filter} onChange={(event) => setFilter(event.target.value)} placeholder={t.search} disabled={!source} /></div><button className="ghost" onClick={toggleVisible} disabled={!visible.length}>{allVisibleSelected ? t.clearSelection : t.selectAll}</button></div>
      </div>
      {!source ? <div className="table-empty"><Video /><strong>{t.noSourceAnalyzed}</strong><span>{t.analyzeToList}</span></div> : <div className="media-table-wrap">
        <table className="media-table">
          <thead><tr><th className="select-column"><input type="checkbox" checked={allVisibleSelected} onChange={toggleVisible} /></th><th className="index-column">#</th><th className="thumbnail-column">{t.thumbnail}</th><th>{t.videoInfo}</th><th>{t.channel}</th><th>{t.duration}</th><th>{t.published}</th><th>{t.views}</th><th>{t.sourceType}</th><th>{t.status}</th></tr></thead>
          <tbody>{visible.map((item, index) => <tr className={selected.has(item.id) ? "selected" : ""} key={item.id} onClick={() => toggle(item)}>
            <td className="select-column"><input type="checkbox" checked={selected.has(item.id)} onChange={() => toggle(item)} onClick={(event) => event.stopPropagation()} /></td>
            <td className="index-column">{item.playlistIndex || index + 1}</td>
            <td className="thumbnail-column"><MediaThumbnail item={item} /></td>
            <td className="video-cell"><strong title={item.title}>{item.title}</strong><div><code>{item.id}</code>{item.description && <span title={item.description}>{item.description}</span>}</div></td>
            <td><div className="channel-cell"><strong>{item.uploader || "—"}</strong><span>{item.uploaderId || item.channelId || ""}</span></div></td>
            <td><span className="metric"><Video />{formatDuration(item.duration)}</span></td>
            <td><span className="metric"><CalendarDays />{formatDate(item.uploadDate)}</span></td>
            <td><span className="metric"><Eye />{formatCount(item.viewCount)}</span></td>
            <td><span className="source-badge">{item.extractor || source.sourceType}</span></td>
            <td><span className={`availability-badge ${item.liveStatus || item.availability || "public"}`}>{item.liveStatus || item.availability || "public"}</span></td>
          </tr>)}</tbody>
        </table>
        {!visible.length && <div className="table-empty compact"><Search /><strong>{t.noResults}</strong></div>}
      </div>}
      {source?.hasMore && <div className="table-footer"><button className="ghost" onClick={loadMore} disabled={busy}>{busy && <LoaderCircle className="spin" />}{t.loadMore}</button></div>}
    </section>

    <div className="sticky-action"><div><strong>{source ? selected.size : urls.split(/\r?\n/).filter(Boolean).length}</strong><span>{t.selected}</span></div><button className="primary large" disabled={busy} onClick={enqueue}>{t.addQueue}</button></div>
  </div>;
}
