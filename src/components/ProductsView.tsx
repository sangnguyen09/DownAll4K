import { useState, type ComponentType } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { AudioLines, BookOpenText, Captions, Clapperboard, Copy, ExternalLink, FileVideo, Globe2, Languages, MessageCircle, Mic2, PencilLine, Volume2, type LucideProps } from "lucide-react";
import { publicErrorMessage } from "../lib/publicErrors";

type Product = {
  nameVi: string;
  nameEn: string;
  summaryVi: string;
  summaryEn: string;
  icon: ComponentType<LucideProps>;
  accent: string;
};

const websiteUrl = "https://ntsgenai.com/";
const contactUrl = "https://zalo.me/0985026855";

// Names, order and texts follow the menu that ntsgenai.com shows after signing in.
const webModules: Product[] = [
  { nameVi: "Chuyển văn bản thành giọng nói", nameEn: "Text to Speech", summaryVi: "Dán văn bản, chọn giọng và tải file giọng nói (kèm phụ đề SRT nếu cần) chỉ trong vài bước.", summaryEn: "Paste text, pick a voice and download the audio (with an SRT subtitle if you want) in a few steps.", icon: AudioLines, accent: "green" },
  { nameVi: "Studio Thuyết Minh Phụ Đề", nameEn: "Subtitle Voice-over Studio", summaryVi: "Lồng tiếng theo từng dòng phụ đề (SRT/VTT/ASS) với nhiều giọng, canh thời gian và quản lý theo dự án.", summaryEn: "Voice subtitles line by line (SRT/VTT/ASS) with multiple voices, timing control and projects.", icon: Clapperboard, accent: "blue" },
  { nameVi: "Lồng tiếng (Dubbing)", nameEn: "Dubbing", summaryVi: "Lồng tiếng từ audio và phụ đề của bạn, hỗ trợ dịch và giữ giọng gốc hoặc chọn giọng khác.", summaryEn: "Dub your audio using subtitles, with translation and the original voice or another voice of your choice.", icon: Mic2, accent: "cyan" },
  { nameVi: "Sửa giọng (Voice Editing)", nameEn: "Voice Editing", summaryVi: "Sửa lời đọc, giữ giọng gốc. Tải đoạn âm thanh mẫu và nhập nội dung bạn muốn đọc lại.", summaryEn: "Correct the words, retain the voice. Upload an audio sample and enter what you want it to say.", icon: PencilLine, accent: "purple" },
  { nameVi: "Chuyển giọng nói thành văn bản", nameEn: "Speech to Text", summaryVi: "Chuyển đổi âm thanh và video thành văn bản với độ chính xác cao, hỗ trợ tiếng Việt.", summaryEn: "Convert audio and video to highly accurate text in multiple languages.", icon: Captions, accent: "blue" },
  { nameVi: "Dịch phụ đề", nameEn: "Subtitle Translation", summaryVi: "Dịch file phụ đề (SRT/VTT/ASS) sang ngôn ngữ khác bằng AI ngữ cảnh, giữ nguyên mốc thời gian.", summaryEn: "Translate subtitle files (SRT/VTT/ASS) into other languages with context-aware AI, keeping timestamps.", icon: Languages, accent: "orange" },
  { nameVi: "Dịch truyện dài (Trung → Việt)", nameEn: "Novel Translation (Chinese → Vietnamese)", summaryVi: "Giữ thống nhất tên riêng, xưng hô và sự kiện qua mọi chương theo Hồ sơ truyện; xuất Word/EPUB.", summaryEn: "A story bible keeps names, forms of address and events consistent across chapters; export to Word/EPUB.", icon: BookOpenText, accent: "green" },
  { nameVi: "Nhân bản giọng", nameEn: "Voice Cloning", summaryVi: "Nhân bản giọng nói từ mẫu âm thanh ngắn để tạo nội dung giọng riêng của bạn.", summaryEn: "Clone voices from short audio samples to create personalized voice content.", icon: Copy, accent: "purple" },
];

const desktopApps: Product[] = [
  { nameVi: "NTSAutosub", nameEn: "NTSAutosub", summaryVi: "Tách phụ đề từ video, dịch nội dung, ghép giọng đọc hoặc lồng tiếng bằng giọng gốc, và tự động hóa CapCut.", summaryEn: "Extract subtitles from videos, translate them, add AI voices or dub with the original voice, and automate CapCut.", icon: FileVideo, accent: "orange" },
  { nameVi: "NTSTextToSpeech", nameEn: "NTSTextToSpeech", summaryVi: "Chuyển văn bản và file phụ đề thành giọng nói đúng mốc thời gian để làm video thuyết minh; có sửa giọng và lồng tiếng.", summaryEn: "Turn text and subtitle files into speech that matches the timing for voice-over videos, with voice editing and dubbing.", icon: Volume2, accent: "cyan" },
];

export function ProductsView({ language }: { language: string }) {
  const isVietnamese = language !== "en";
  const [error, setError] = useState("");

  async function visit(url: string) {
    setError("");
    try {
      await openUrl(url);
    } catch (reason) {
      setError(publicErrorMessage(reason, language, "external"));
    }
  }

  const grid = (products: Product[], label: string) => <div className="product-grid">
    {products.map((product) => <article className="product-card" key={product.nameEn}>
      <div className={`product-icon ${product.accent}`}><product.icon /></div>
      <div className="product-body"><span className="product-label">{label}</span><h3>{isVietnamese ? product.nameVi : product.nameEn}</h3><p>{isVietnamese ? product.summaryVi : product.summaryEn}</p></div>
      <div className="product-footer"><button className="ghost" onClick={() => visit(contactUrl)}><MessageCircle />{isVietnamese ? "Liên hệ" : "Contact"}</button></div>
    </article>)}
  </div>;

  return <section className="products-page">
    <div className="page-hero products-hero">
      <div><span className="eyebrow">NTS GEN AI</span><h2>{isVietnamese ? "Một nền tảng, mọi công cụ Gen AI" : "One platform, every Gen AI tool"}</h2><p>{isVietnamese ? "Tạo giọng nói, lồng tiếng, phụ đề và bản dịch cho video, podcast và mọi nội dung, trên web hoặc bằng phần mềm máy tính." : "Create voices, dubbing, subtitles and translations for videos, podcasts and any content, on the web or with desktop software."}</p></div>
      <button className="primary" onClick={() => visit(websiteUrl)}><Globe2 />{isVietnamese ? "Mở ntsgenai.com" : "Open ntsgenai.com"}<ExternalLink /></button>
    </div>
    {error && <div className="error-box">{error}</div>}
    <h3 className="products-heading">{isVietnamese ? "Công cụ trên web ntsgenai.com" : "Tools on ntsgenai.com"}</h3>
    {grid(webModules, "WEB")}
    <h3 className="products-heading">{isVietnamese ? "Phần mềm cho máy tính Windows" : "Desktop software for Windows"}</h3>
    {grid(desktopApps, "WINDOWS")}
    <div className="product-note"><MessageCircle /><div><strong>{isVietnamese ? "Tư vấn qua Zalo: 0985 026 855" : "Zalo support: 0985 026 855"}</strong><span>{isVietnamese ? "Nhấn Liên hệ để nhắn tin trực tiếp với đội ngũ NTS Gen AI." : "Select Contact to message the NTS Gen AI team directly."}</span></div></div>
  </section>;
}
