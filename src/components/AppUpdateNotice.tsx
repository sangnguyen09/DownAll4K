import { AlertTriangle, DownloadCloud, LoaderCircle, ShieldCheck, X } from "lucide-react";
import { dictionary, type Language } from "../lib/i18n";
import type { AppUpdateInfo, AppUpdateProgress } from "../types";
import type { AppUpdateError } from "../lib/useAppUpdate";

type Props = {
  language: string;
  update: AppUpdateInfo;
  progress: AppUpdateProgress | null;
  installing: boolean;
  error: AppUpdateError;
  activeJobs?: number;
  onInstall: () => void;
  onClose: () => void;
};

function UpdateContent({ language, update, progress, installing, error, activeJobs = 0, onInstall, onClose }: Props) {
  const t = dictionary[(language === "en" ? "en" : "vi") as Language];
  const blocked = activeJobs > 0;
  const percent = progress?.percent == null ? null : Math.max(0, Math.min(100, Math.round(progress.percent)));
  const progressLabel = progress?.phase === "preparing" ? t.updatePreparing : t.updateDownloading;

  return <section className="app-update-panel modal" aria-labelledby="app-update-title">
    <div className="app-update-head">
      <span className="app-update-icon"><DownloadCloud /></span>
      <div>
        <span className="eyebrow">DOWNALL4K</span>
        <h2 id="app-update-title">{t.updateAvailable} <strong>v{update.version}</strong></h2>
        <p>{t.updateAvailableDescription}</p>
      </div>
      <button type="button" className="app-update-close" onClick={onClose} disabled={installing} aria-label={t.updateClose}><X /></button>
    </div>

    {update.notes ? <div className="app-update-notes"><strong>{t.updateReleaseNotes}</strong><p>{update.notes}</p></div> : null}

    {installing && progress ? <div className="app-update-progress" role="status" aria-live="polite">
      <div><span>{progressLabel}</span><strong>{percent == null ? "…" : `${percent}%`}</strong></div>
      <div className={percent == null ? "indeterminate" : ""}><span style={percent == null ? undefined : { width: `${percent}%` }} /></div>
    </div> : null}

    {blocked || error === "jobs-active" ? <div className="app-update-warning"><AlertTriangle /><div><strong>{t.updateBlockedTitle}</strong><p>{t.updateBlockedDescription}</p></div></div> : null}
    {error === "generic" ? <div className="app-update-error"><AlertTriangle /><span>{t.updateError}</span></div> : null}

    <div className="app-update-actions">
      <button type="button" className="ghost" onClick={onClose} disabled={installing}>{t.updateLater}</button>
      <button type="button" className="primary" onClick={onInstall} disabled={installing || blocked}>
        {installing ? <LoaderCircle className="spin" /> : <ShieldCheck />}
        {error ? t.updateTryAgain : t.updateNow}
      </button>
    </div>
  </section>;
}

export function AppUpdateNotice(props: Props) {
  return <div className="app-update-overlay" role="presentation" onMouseDown={() => { if (!props.installing) props.onClose(); }}>
    <div role="dialog" aria-modal="true" aria-labelledby="app-update-title" onMouseDown={(event) => event.stopPropagation()}>
      <UpdateContent {...props} />
    </div>
  </div>;
}
