import { useEffect, useState } from "react";
import { Cookie, Globe2, LoaderCircle, LogIn, Plus, Trash2 } from "lucide-react";
import { api } from "../lib/api";
import { publicErrorMessage } from "../lib/publicErrors";
import type { BrowserProfile } from "../types";

type Props = { t: Record<string, string>; language: string };

export function BrowserProfilesView({ t, language }: Props) {
  const [profiles, setProfiles] = useState<BrowserProfile[]>([]);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");

  async function load() {
    try { setProfiles(await api.browserProfiles()); } catch (reason) { setError(publicErrorMessage(reason, language, "browser")); }
  }

  useEffect(() => {
    load();
    const timer = window.setInterval(load, 3000);
    return () => window.clearInterval(timer);
  }, []);

  async function create() {
    if (!name.trim()) return;
    setBusy(true); setMessage(""); setError("");
    try {
      await api.createBrowserProfile(name.trim());
      setName("");
      await load();
    } catch (reason) { setError(publicErrorMessage(reason, language, "browser")); } finally { setBusy(false); }
  }

  async function openProfile(profile: BrowserProfile) {
    setMessage(""); setError("");
    try {
      await api.openBrowserProfile(profile.id);
      setMessage(`${t.browserProfileOpened}: ${profile.name}`);
    } catch (reason) { setError(publicErrorMessage(reason, language, "browser")); }
  }

  async function remove(profile: BrowserProfile) {
    if (profile.id === "default" || !window.confirm(t.deleteBrowserProfileConfirm)) return;
    setBusy(true); setMessage(""); setError("");
    try { await api.deleteBrowserProfile(profile.id); await load(); } catch (reason) { setError(publicErrorMessage(reason, language, "browser")); } finally { setBusy(false); }
  }

  return <div className="browser-profiles-page">
    <section className="card browser-profiles-card">
      <div className="section-title"><div><span className="eyebrow">BROWSER PROFILES</span><h2>{t.browserProfiles}</h2><p>{t.browserProfilesHint}</p></div><Globe2 /></div>
      <div className="browser-profile-create"><input value={name} maxLength={64} onChange={(event) => setName(event.target.value)} placeholder={t.browserProfileName} onKeyDown={(event) => { if (event.key === "Enter") create(); }} /><button className="primary" onClick={create} disabled={busy || !name.trim()}>{busy ? <LoaderCircle className="spin" /> : <Plus />}{t.createBrowserProfile}</button></div>
      {message && <div className="profile-message">{message}</div>}
      {error && <div className="error-box">{error}</div>}
      <div className="browser-profile-list">{profiles.map((profile) => <article className="browser-profile-row" key={profile.id}>
        <div className="browser-profile-icon"><Globe2 /></div>
        <div className="browser-profile-info"><strong>{profile.name}</strong><span>{profile.id}</span><small className={profile.hasCookies ? "has-cookies" : ""}><Cookie />{profile.hasCookies ? t.cookiesReady : t.cookiesMissing}</small></div>
        <div className="browser-profile-actions"><button className="ghost icon-text" onClick={() => openProfile(profile)}><LogIn />{t.openForLogin}</button><button className="ghost icon-only danger" title={t.deleteBrowserProfile} disabled={profile.id === "default" || busy} onClick={() => remove(profile)}><Trash2 /></button></div>
      </article>)}</div>
    </section>
  </div>;
}
