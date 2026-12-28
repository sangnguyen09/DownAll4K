import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Ban, ChevronDown, ChevronUp, FolderOpen, Pause, Play, RefreshCcw, Terminal } from "lucide-react";
import type { Job, JobLog } from "../types";
import { api } from "../lib/api";
import { publicErrorMessage, publicLogMessage } from "../lib/publicErrors";
import "../logs.css";

type QueueViewProps = { t: Record<string, string>; language: string; jobs: Job[]; onChange: () => void };

function formatMegabytes(bytes?: number) {
  if (bytes == null) return "";
  const megabytes = bytes / 1024 / 1024;
  return `${megabytes.toFixed(megabytes >= 100 ? 0 : 1)} MB`;
}

export function QueueView({ t, language, jobs, onChange }: QueueViewProps) {
  const [opened, setOpened] = useState<Set<string>>(new Set());
  const [logs, setLogs] = useState<Record<string, JobLog[]>>({});
  const [actionError, setActionError] = useState("");
  const consoles = useRef<Record<string, HTMLDivElement | null>>({});

  useEffect(() => {
    const unlisten = listen<JobLog>("job://log", (event) => {
      const log = event.payload;
      setLogs((current) => ({ ...current, [log.jobId]: [...(current[log.jobId] || []), log].slice(-500) }));
    });
    return () => { unlisten.then((dispose) => dispose()); };
  }, []);

  useEffect(() => {
    opened.forEach((jobId) => {
      const consoleElement = consoles.current[jobId];
      if (consoleElement) consoleElement.scrollTop = consoleElement.scrollHeight;
    });
  }, [logs, opened]);

  async function action(fn: (id: string) => Promise<void>, id: string) {
    setActionError("");
    try {
      await fn(id);
      setTimeout(onChange, 250);
    } catch (reason) {
      setActionError(publicErrorMessage(reason, language, "job"));
    }
  }

  async function reveal(path: string) {
    setActionError("");
    try {
      await api.reveal(path);
    } catch (reason) {
      setActionError(publicErrorMessage(reason, language, "job"));
    }
  }

  async function toggleLogs(jobId: string) {
    if (opened.has(jobId)) {
      setOpened((current) => { const next = new Set(current); next.delete(jobId); return next; });
      return;
    }
    setOpened((current) => new Set(current).add(jobId));
    if (!logs[jobId]) {
      try {
        const history = await api.jobLogs(jobId, 300);
        setLogs((current) => ({ ...current, [jobId]: history }));
      } catch {
        console.error("Unable to load job logs");
      }
    }
  }

  return <section className="card full-card">
    <div className="page-heading"><div><span className="eyebrow">LIVE</span><h2>{t.queue}</h2><p>{jobs.filter((job) => job.status === "downloading").length} active · {jobs.length} total</p></div></div>
    {actionError && <div className="error-box">{actionError}</div>}
    {!jobs.length ? <div className="empty-state">{t.emptyQueue}</div> : <div className="job-list">{jobs.map((job) => {
      const isOpen = opened.has(job.id);
      const jobLogs = logs[job.id] || [];
      const transferred = job.downloadedBytes != null ? `${formatMegabytes(job.downloadedBytes)}${job.totalBytes ? ` / ${formatMegabytes(job.totalBytes)}` : ""}` : "";
      const progressDetails = [
        job.progress > 0 ? `${job.progress.toFixed(1)}%` : "",
        transferred ? `Đã tải ${transferred}` : "",
        job.speed || "",
      ].filter(Boolean).join(" · ");
      return <article className="job-card" key={job.id}>
        <div className="job-top">
          <div><span className={`status ${job.status}`}>{job.status}</span><h3>{job.title}</h3><p>{job.stage}{job.speed ? ` · ${job.speed}` : ""}{job.eta ? ` · ETA ${job.eta}` : ""}</p></div>
          <div className="job-actions">
            {["downloading", "probing", "postprocessing"].includes(job.status) && <button title={t.pause} onClick={() => action(api.pause, job.id)}><Pause /></button>}
            {["interrupted", "cancelled"].includes(job.status) && <button title={t.resume} onClick={() => action(api.resume, job.id)}><Play /></button>}
            {job.status === "failed" && <button title={t.retry} onClick={() => action(api.retry, job.id)}><RefreshCcw /></button>}
            {job.outputPath && <button title={t.open} onClick={() => reveal(job.outputPath!)}><FolderOpen /></button>}
            <button className={isOpen ? "active log-button" : "log-button"} title="Download log" onClick={() => toggleLogs(job.id)}><Terminal />{isOpen ? <ChevronUp className="log-chevron" /> : <ChevronDown className="log-chevron" />}</button>
            {!['completed', 'cancelled'].includes(job.status) && <button title={t.cancel} onClick={() => action(api.cancel, job.id)}><Ban /></button>}
          </div>
        </div>
        <div className="progress-track"><div style={{ width: `${Math.max(0, Math.min(100, job.progress))}%` }} /></div>
        <div className="job-bottom"><span>{progressDetails || "Đang nhận dữ liệu"}</span><span className="path" title={job.outputPath || job.url}>{job.outputPath || job.url}</span></div>
        {job.error && <div className="error-box">{publicErrorMessage(job.error, language, "job")}</div>}
        {isOpen && <div className="log-panel">
          <div className="log-header"><span><Terminal /> Download log</span><small>{jobLogs.length} lines</small></div>
          <div className="log-console" ref={(element) => { consoles.current[job.id] = element; }}>
            {!jobLogs.length ? <div className="log-empty">Waiting for log output...</div> : jobLogs.map((log) => <div className={`log-line ${log.level}`} key={`${log.id}-${log.createdAt}`}><time>{new Date(log.createdAt).toLocaleTimeString()}</time><b>{log.level}</b><span>{publicLogMessage(log.message, language)}</span></div>)}
          </div>
        </div>}
      </article>;
    })}</div>}
  </section>;
}
