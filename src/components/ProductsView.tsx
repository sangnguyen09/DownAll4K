import { useState, type ComponentType } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Captions, Clapperboard, ExternalLink, Globe2, Languages, Mic2, ShoppingBag, type LucideProps } from "lucide-react";
import { publicErrorMessage } from "../lib/publicErrors";

type Product = {
  name: string;
  summaryVi: string;
  summaryEn: string;
  url: string;
  icon: ComponentType<LucideProps>;
  accent: string;
};

const products: Product[] = [
  { name: "NTS Autosub", summaryVi: "Tạo phụ đề tự động, dịch, lồng tiếng và xử lý video cho nhà sáng tạo nội dung.", summaryEn: "Automatic subtitles, translation, dubbing, and video processing for content creators.", url: "https://ntstool.com/", icon: Captions, accent: "green" },
  { name: "NTS Video Creator", summaryVi: "Tạo và biên tập video hàng loạt với các công cụ hỗ trợ quy trình sản xuất nội dung.", summaryEn: "Create and edit videos in batches with tools for streamlined content production.", url: "https://ntstool.com/nts-tool-videocreator/", icon: Clapperboard, accent: "blue" },
  { name: "NTS Text To Speech", summaryVi: "Chuyển văn bản thành giọng nói, quản lý nội dung và xuất audio phục vụ video.", summaryEn: "Convert text to speech, manage scripts, and export audio for video production.", url: "https://ntstool.com/nts-text-to-speech/", icon: Mic2, accent: "purple" },
  { name: "NTS Translator", summaryVi: "Dịch văn bản và nội dung đa ngôn ngữ phục vụ công việc sáng tạo và biên tập.", summaryEn: "Translate multilingual text and content for creative and editing workflows.", url: "https://ntstool.com/nts-translator/", icon: Languages, accent: "orange" },
  { name: "NTS GenAI", summaryVi: "Nền tảng website hỗ trợ nhiều công cụ GenAI phục vụ sáng tạo nội dung, hình ảnh, âm thanh và video.", summaryEn: "A web platform offering multiple GenAI tools for content, image, audio, and video creation.", url: "https://ntsgenai.com/", icon: Globe2, accent: "cyan" },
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
      <div><span className="eyebrow">NTS ECOSYSTEM</span><h2>{isVietnamese ? "Sản phẩm NTS Tool" : "NTS Tool products"}</h2><p>{isVietnamese ? "Khám phá các công cụ hỗ trợ sản xuất, dịch thuật và phát triển nội dung đang được cung cấp trên website NTS Tool." : "Explore tools for production, translation, and content creation available from the NTS Tool website."}</p></div>
      <button className="primary" onClick={() => visit("https://ntstool.com/")}><ShoppingBag />{isVietnamese ? "Mở cửa hàng" : "Open store"}<ExternalLink /></button>
    </div>
    {error && <div className="error-box">{error}</div>}
    <div className="product-grid">
      {products.map((product) => <article className="product-card" key={product.name}>
        <div className={`product-icon ${product.accent}`}><product.icon /></div>
        <div className="product-body"><span className="product-label">NTS SOFTWARE</span><h3>{product.name}</h3><p>{isVietnamese ? product.summaryVi : product.summaryEn}</p></div>
        <div className="product-footer"><button className="ghost" onClick={() => visit(product.url)}>{isVietnamese ? "Xem sản phẩm" : "View product"}<ExternalLink /></button></div>
      </article>)}
    </div>
    <div className="product-note"><ShoppingBag /><div><strong>{isVietnamese ? "Xem thông tin chi tiết trên website" : "View details on the website"}</strong><span>{isVietnamese ? "Nhấn Xem sản phẩm để truy cập trang giới thiệu chính thức của từng công cụ." : "Select View product to open the official page for each tool."}</span></div></div>
  </section>;
}
