import { FolderOpen, Search, Trash2 } from "lucide-react";
import type { HistoryItem } from "../types";
import { api } from "../lib/api";

type Props = {
  t: Record<string, string>;
  items: HistoryItem[];
  filter: string;
  setFilter: (value: string) => void;
  onChange: () => void;
};

export function HistoryView({ t, items, filter, setFilter, onChange }: Props) {
  async function remove(id: number) {
    await api.removeHistory(id);
    onChange();
  }

  return <section className="card full-card">
    <div className="page-heading">
      <div><span className="eyebrow">ARCHIVE</span><h2>{t.history}</h2><p>{items.length} completed downloads</p></div>
      <div className="search large-search"><Search size={16} /><input value={filter} onChange={(event) => setFilter(event.target.value)} placeholder={t.search} /></div>
    </div>
    {!items.length ? <div className="empty-state">{t.emptyHistory}</div> : <div className="history-list">{items.map((item) => <article className="history-row" key={item.id}>
      <div className="history-icon">✓</div>
      <div><h3>{item.title}</h3><p>{item.uploader || item.extractor || "Media"} · {new Date(item.completedAt).toLocaleString()}</p><span>{item.outputPath}</span></div>
      <div className="job-actions"><button onClick={() => api.reveal(item.outputPath)} title={t.open}><FolderOpen /></button><button onClick={() => remove(item.id)} title={t.remove}><Trash2 /></button></div>
    </article>)}</div>}
  </section>;
}
