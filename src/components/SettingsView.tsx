import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { CheckCircle2, FolderOpen, LoaderCircle } from "lucide-react";
import { api } from "../lib/api";
import { publicErrorMessage } from "../lib/publicErrors";
import type { Settings, ToolVersions } from "../types";

type Props = { t: Record<string, string>; value: Settings; onSaved: (value: Settings) => void };

export function SettingsView({ t, value, onSaved }: Props) {
  const [settings, setSettings] = useState(value);
  const [versions, setVersions] = useState<ToolVersions>({});
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => { api.versions().then(setVersions).catch((reason) => setMessage(publicErrorMessage(reason, settings.language))); }, []);

  async function save() {
    setBusy(true);
    try {
      const next = await api.saveSettings(settings);
      onSaved(next);
      setMessage(settings.language === "en" ? "Settings saved." : "Đã lưu cài đặt.");
    } catch (reason) {
      setMessage(publicErrorMessage(reason, settings.language, "settings"));
    } finally { setBusy(false); }
  }

  async function chooseOutputDirectory() {
    setMessage("");
    try {
      const value = await open({ directory: true, multiple: false, defaultPath: settings.defaultOutputDir });
      if (typeof value === "string") {
        setSettings((current) => ({ ...current, defaultOutputDir: value }));
      }
    } catch (reason) {
      setMessage(publicErrorMessage(reason, settings.language, "settings"));
    }
  }

  return <div className="settings-grid">
    <section className="card">
      <div className="section-title"><div><span className="eyebrow">APP</span><h2>{t.settings}</h2></div></div>
      <div className="form-stack">
        <label>{t.language}<select value={settings.language} onChange={(event) => setSettings({ ...settings, language: event.target.value })}><option value="vi">Tiếng Việt</option><option value="en">English</option></select></label>
        <label>{t.concurrency}<input type="number" min="1" max="8" value={settings.concurrency} onChange={(event) => setSettings({ ...settings, concurrency: Number(event.target.value) })} /></label>
        <label>Duplicate policy<select value={settings.duplicatePolicy} onChange={(event) => setSettings({ ...settings, duplicatePolicy: event.target.value })}><option value="skip">Skip existing</option><option value="allow">Allow duplicate</option></select></label>
        <label>{t.output}<div className="input-action"><input value={settings.defaultOutputDir} readOnly title={settings.defaultOutputDir} /><button type="button" onClick={chooseOutputDirectory} title={t.browse} aria-label={t.browse}><FolderOpen /></button></div></label>
      </div>
    </section>
    <section className="card tools-card">
      <div className="section-title"><div><span className="eyebrow">RUNTIME</span><h2>{t.tools}</h2></div></div>
      {Object.entries({ "yt-dlp": versions.ytDlp, ffmpeg: versions.ffmpeg, ffprobe: versions.ffprobe }).map(([name, version]) => <div className="tool-row" key={name}><div><strong>{name}</strong><span>{version || t.missing}</span></div>{version && <CheckCircle2 />}</div>)}
    </section>
    <div className="settings-footer">{message && <span>{message}</span>}<button className="primary large" onClick={save} disabled={busy}>{busy ? <LoaderCircle className="spin" /> : null}{t.save}</button></div>
  </div>;
}
