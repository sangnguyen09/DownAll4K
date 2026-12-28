import { useState, type ComponentType } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { AudioLines, Captions, Clapperboard, ExternalLink, Globe2, Languages, MessageCircle, Mic2, Music, type LucideProps } from "lucide-react";
import { publicErrorMessage } from "../lib/publicErrors";

type Service = {
  nameVi: string;
  nameEn: string;
  summaryVi: string;
  summaryEn: string;
  icon: ComponentType<LucideProps>;
  accent: string;
  comingSoon?: boolean;
};

const websiteUrl = "https://ntsgenai.com/";
const contactUrl = "https://zalo.me/0985026855";

// Texts follow the service list on https://ntsgenai.com
const services: Service[] = [
  { nameVi: "Chuyển văn bản thành giọng nói", nameEn: "Text to Speech", summaryVi: "Hàng trăm giọng AI tự nhiên đa ngôn ngữ, canh thời gian phụ đề chuẩn xác, tính phí minh bạch theo ký tự.", summaryEn: "Hundreds of natural AI voices across many languages, precise subtitle timing, and transparent per-character pricing.", icon: AudioLines, accent: "green" },
  { nameVi: "Nhân bản giọng nói", nameEn: "Voice Cloning", summaryVi: "Tạo giọng đọc riêng của bạn chỉ từ một mẫu âm thanh ngắn.", summaryEn: "Create your own custom voice from just a short audio sample.", icon: Mic2, accent: "purple" },
  { nameVi: "Giọng nói thành văn bản", nameEn: "Speech to Text", summaryVi: "Bóc băng và tạo phụ đề tự động từ audio/video với độ chính xác cao.", summaryEn: "Transcribe and auto-generate subtitles from audio/video with high accuracy.", icon: Captions, accent: "blue" },
  { nameVi: "Dịch văn bản & phụ đề", nameEn: "Text & Subtitle Translation", summaryVi: "Dịch văn bản và file phụ đề (SRT/VTT/ASS) sang nhiều ngôn ngữ, giữ định dạng.", summaryEn: "Translate text and subtitle files (SRT/VTT/ASS) into many languages, keeping format.", icon: Languages, accent: "orange" },
  { nameVi: "Lồng tiếng video", nameEn: "Video Dubbing", summaryVi: "Lồng tiếng video sang nhiều ngôn ngữ, giữ cảm xúc và khớp khẩu hình.", summaryEn: "Dub videos into many languages while preserving emotion and lip-sync.", icon: Clapperboard, accent: "cyan", comingSoon: true },
  { nameVi: "Tạo nhạc & âm thanh AI", nameEn: "AI Music & Audio", summaryVi: "Sinh nhạc nền và hiệu ứng âm thanh độc quyền bằng AI cho dự án của bạn.", summaryEn: "Generate royalty-free background music and sound effects with AI.", icon: Music, accent: "purple", comingSoon: true },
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

  return <section className="products-page">
    <div className="page-hero products-hero">
      <div><span className="eyebrow">NTS GEN AI</span><h2>{isVietnamese ? "Một nền tảng, mọi công cụ Gen AI" : "One platform, every Gen AI tool"}</h2><p>{isVietnamese ? "Biến văn bản thành giọng nói tự nhiên chỉ trong vài giây. Tạo lồng tiếng chuyên nghiệp cho video, podcast và mọi nội dung, có credit miễn phí mỗi ngày." : "Turn text into natural-sounding voices in seconds. Create professional voiceovers for videos, podcasts and any content, with free credits every day."}</p></div>
      <button className="primary" onClick={() => visit(websiteUrl)}><Globe2 />{isVietnamese ? "Mở ntsgenai.com" : "Open ntsgenai.com"}<ExternalLink /></button>
    </div>
    {error && <div className="error-box">{error}</div>}
    <div className="product-grid">
      {services.map((service) => <article className="product-card" key={service.nameEn}>
        <div className={`product-icon ${service.accent}`}><service.icon /></div>
        <div className="product-body"><span className="product-label">{service.comingSoon ? (isVietnamese ? "SẮP RA MẮT" : "COMING SOON") : "NTS GEN AI"}</span><h3>{isVietnamese ? service.nameVi : service.nameEn}</h3><p>{isVietnamese ? service.summaryVi : service.summaryEn}</p></div>
        <div className="product-footer"><button className="ghost" onClick={() => visit(contactUrl)}><MessageCircle />{isVietnamese ? "Liên hệ" : "Contact"}</button></div>
      </article>)}
    </div>
    <div className="product-note"><MessageCircle /><div><strong>{isVietnamese ? "Tư vấn qua Zalo: 0985 026 855" : "Zalo support: 0985 026 855"}</strong><span>{isVietnamese ? "Nhấn Liên hệ để nhắn tin trực tiếp với đội ngũ NTS Gen AI." : "Select Contact to message the NTS Gen AI team directly."}</span></div></div>
  </section>;
}
