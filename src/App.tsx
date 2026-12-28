import { useCallback, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Download, DownloadCloud, Globe2, History, Languages, LifeBuoy, ListVideo, PackageOpen, Settings as SettingsIcon, Sparkles, type LucideIcon } from "lucide-react";
import { AppUpdateNotice } from "./components/AppUpdateNotice";
import { BrandLogo } from "./components/BrandLogo";
import { BrowserProfilesView } from "./components/BrowserProfilesView";
import { DownloadView } from "./components/DownloadView";
import { HistoryView } from "./components/HistoryView";
import { ProductsView } from "./components/ProductsView";
import { QueueView } from "./components/QueueView";
import { SettingsView } from "./components/SettingsView";
import { SupportView } from "./components/SupportView";
import { ThemeToggle } from "./components/ThemeToggle";
import { api } from "./lib/api";
import { dictionary, type Language } from "./lib/i18n";
import { useAppUpdate } from "./lib/useAppUpdate";
import type { HistoryItem, Job, JobStateEvent, ProgressEvent, Settings } from "./types";

type Tab = "download" | "queue" | "history" | "profiles" | "products" | "support" | "settings";

export default function App() {
  const [tab, setTab] = useState<Tab>("download");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [jobs, setJobs] = useState<Job[]>([]);
  const [history, setHistory] = useState<HistoryItem[]>([]);
  const [historyFilter, setHistoryFilter] = useState("");
  const [updateDialogOpen, setUpdateDialogOpen] = useState(false);
  const appUpdate = useAppUpdate();
  const t = useMemo(() => dictionary[(settings?.language as Language) || "vi"], [settings?.language]);
  const refreshJobs = useCallback(() => api.jobs().then(setJobs).catch(console.error), []);
  const refreshHistory = useCallback(() => api.history(historyFilter).then(setHistory).catch(console.error), [historyFilter]);

  useEffect(() => { api.settings().then(setSettings).catch(console.error); }, []);
  useEffect(() => { refreshJobs(); }, [refreshJobs]);
  useEffect(() => { refreshHistory(); }, [refreshHistory]);
  useEffect(() => {
    const unsubs: Promise<() => void>[] = [];
    unsubs.push(listen<ProgressEvent>("job://progress", (event) => setJobs((rows) => rows.map((job) => {
      if (job.id !== event.payload.jobId) return job;
      const downloadedBytes = event.payload.downloadedBytes == null
        ? job.downloadedBytes
        : Math.max(job.downloadedBytes || 0, event.payload.downloadedBytes);
      return {
        ...job,
        progress: event.payload.progress,
        speed: event.payload.speed || job.speed,
        eta: event.payload.eta || job.eta,
        downloadedBytes,
        totalBytes: event.payload.totalBytes || job.totalBytes,
      };
    }))));
    unsubs.push(listen<JobStateEvent>("job://state", refreshJobs));
    unsubs.push(listen("job://created", refreshJobs));
    unsubs.push(listen("job://completed", () => { refreshJobs(); refreshHistory(); }));
    return () => { unsubs.forEach((promise) => promise.then((dispose) => dispose())); };
  }, [refreshJobs, refreshHistory]);

  if (!settings) return <div className="splash"><Sparkles /><strong>DownAll4K</strong></div>;
  const nav: { id: Tab; label: string; icon: LucideIcon; badge?: number }[] = [
    { id: "download", label: t.download, icon: Download },
    { id: "queue", label: t.queue, icon: ListVideo, badge: jobs.filter((job) => !["completed", "cancelled", "failed"].includes(job.status)).length },
    { id: "history", label: t.history, icon: History },
    { id: "profiles", label: t.browserProfiles, icon: Globe2 },
    { id: "products", label: t.products, icon: PackageOpen },
    { id: "support", label: t.support, icon: LifeBuoy },
    { id: "settings", label: t.settings, icon: SettingsIcon },
  ];

  const activeJobCount = jobs.filter((job) => !["completed", "cancelled", "failed"].includes(job.status)).length;

  return <><div className="app-shell">
    <aside>
      <div className="brand"><div className="brand-mark"><BrandLogo /></div><div><strong>DownAll4K</strong></div></div>
      <nav>{nav.map((item) => <button key={item.id} className={tab === item.id ? "active" : ""} onClick={() => setTab(item.id)}><item.icon /><span>{item.label}</span>{item.badge ? <b>{item.badge}</b> : null}</button>)}</nav>
      <div className="sidebar-foot">
        {appUpdate.update ? <button className="sidebar-update" onClick={() => setUpdateDialogOpen(true)}><DownloadCloud /><span>{t.updateButton} v{appUpdate.update.version}</span></button> : null}
        <div className="sidebar-controls"><button onClick={() => setSettings({ ...settings, language: settings.language === "vi" ? "en" : "vi" })}><Languages /><span>{settings.language === "vi" ? "English" : "Tiếng Việt"}</span></button><ThemeToggle title={t.theme} /></div>
        <small>{appUpdate.runtime ? `v${appUpdate.runtime.version} · ` : ""}{t.appCopyright}</small>
      </div>
    </aside>
    <main>
      <header><div><span className="eyebrow">DOWNALL4K</span><h1>{nav.find((item) => item.id === tab)?.label}</h1><p>{t.subtitle}</p></div><div className="header-actions"><div className="header-status"><span /><div><strong>{t.ready}</strong><small>{settings.concurrency} workers</small></div></div></div></header>
      <div className="content">
        {tab === "download" && <DownloadView t={t} settings={settings} onQueued={() => { refreshJobs(); setTab("queue"); }} />}
        {tab === "queue" && <QueueView t={t} language={settings.language} jobs={jobs} onChange={refreshJobs} />}
        {tab === "history" && <HistoryView t={t} items={history} filter={historyFilter} setFilter={setHistoryFilter} onChange={refreshHistory} />}
        {tab === "profiles" && <BrowserProfilesView t={t} language={settings.language} />}
        {tab === "products" && <ProductsView language={settings.language} />}
        {tab === "support" && <SupportView language={settings.language} />}
        {tab === "settings" && <SettingsView t={t} value={settings} onSaved={setSettings} />}
      </div>
    </main>
  </div>{updateDialogOpen && appUpdate.update ? <AppUpdateNotice
    language={settings.language}
    update={appUpdate.update}
    progress={appUpdate.progress}
    installing={appUpdate.installing}
    error={appUpdate.error}
    activeJobs={activeJobCount}
    onInstall={appUpdate.install}
    onClose={() => setUpdateDialogOpen(false)}
  /> : null}</>;
}
