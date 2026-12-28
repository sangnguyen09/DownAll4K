import { useState, type ComponentType } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ExternalLink, Facebook, Globe2, MessageCircle, Phone, Scale, Users, Youtube, type LucideProps } from "lucide-react";
import { publicErrorMessage } from "../lib/publicErrors";

type SupportChannel = {
  title: string;
  value: string;
  descriptionVi: string;
  descriptionEn: string;
  url: string;
  icon: ComponentType<LucideProps>;
  accent: string;
};

const sourceUrl = "https://github.com/sangnguyen09/DownAll4K";

const channels: SupportChannel[] = [
  { title: "Zalo", value: "0985 026 855", descriptionVi: "Liên hệ trực tiếp để được tư vấn sản phẩm.", descriptionEn: "Contact the team directly for product assistance.", url: "https://zalo.me/0985026855", icon: Phone, accent: "zalo" },
  { title: "Facebook Fanpage", value: "NTS Tool", descriptionVi: "Theo dõi thông báo, cập nhật sản phẩm và gửi tin nhắn hỗ trợ.", descriptionEn: "Follow product announcements and send support messages.", url: "https://www.facebook.com/ntstool", icon: Facebook, accent: "facebook" },
  { title: "YouTube", value: "NTS Tool", descriptionVi: "Xem video hướng dẫn sử dụng và các nội dung cập nhật.", descriptionEn: "Watch usage tutorials and product update videos.", url: "https://www.youtube.com/channel/UCduIMFQGBWb2wm41XcKlTvw", icon: Youtube, accent: "youtube" },
  { title: "Facebook Group", value: "Cộng Đồng NTS Tools", descriptionVi: "Trao đổi kinh nghiệm và nhận hỗ trợ từ cộng đồng người dùng.", descriptionEn: "Share experience and receive help from the user community.", url: "https://www.facebook.com/groups/6308934275831978", icon: Users, accent: "group" },
  { title: "Zalo Group", value: "Nhóm hỗ trợ NTS", descriptionVi: "Tham gia nhóm Zalo hỗ trợ và trao đổi nhanh.", descriptionEn: "Join the Zalo group for fast support and discussion.", url: "https://zalo.me/g/jnhrmh701", icon: MessageCircle, accent: "zalo" },
  { title: "Website", value: "ntstool.com", descriptionVi: "Xem sản phẩm, thông tin mua hàng và các bài viết hướng dẫn.", descriptionEn: "Browse products, purchasing information, and guides.", url: "https://ntstool.com", icon: Globe2, accent: "website" },
];

export function SupportView({ language }: { language: string }) {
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

  return <section className="support-page">
    <div className="page-hero support-hero"><div><span className="eyebrow">HELP & COMMUNITY</span><h2>{isVietnamese ? "Trung tâm hỗ trợ" : "Support center"}</h2><p>{isVietnamese ? "Chọn kênh phù hợp để liên hệ đội ngũ NTS Tool hoặc tham gia cộng đồng người dùng." : "Choose a channel to contact the NTS Tool team or join the user community."}</p></div><div className="support-phone"><Phone /><div><small>{isVietnamese ? "Hotline / Zalo" : "Hotline / Zalo"}</small><strong>0985 026 855</strong></div></div></div>
    {error && <div className="error-box">{error}</div>}
    <div className="support-grid">
      {channels.map((channel) => <button className="support-card" key={channel.title} onClick={() => visit(channel.url)}>
        <span className={`support-icon ${channel.accent}`}><channel.icon /></span><span className="support-copy"><small>{channel.title}</small><strong>{channel.value}</strong><span>{isVietnamese ? channel.descriptionVi : channel.descriptionEn}</span></span><ExternalLink className="support-external" />
      </button>)}
    </div>
    <div className="support-guidance"><MessageCircle /><div><strong>{isVietnamese ? "Khi cần hỗ trợ kỹ thuật" : "When requesting technical support"}</strong><p>{isVietnamese ? "Hãy gửi kèm ảnh lỗi, phiên bản ứng dụng, đường dẫn đang xử lý và mô tả các bước gây ra lỗi để được hỗ trợ nhanh hơn." : "Include an error screenshot, app version, the URL being processed, and reproduction steps for faster assistance."}</p></div></div>
    <div className="support-guidance"><Scale /><div><strong>DownAll4K © 2026 NTS Tool</strong><p>{isVietnamese ? "Phần mềm tự do theo giấy phép AGPL-3.0, không kèm bảo hành. Bản sửa đổi phải giữ nguyên dòng ghi công này và công khai mã nguồn." : "Free software under AGPL-3.0, provided without warranty. Modified versions must keep this credit and publish their source."} <button className="ghost" onClick={() => visit(sourceUrl)}>{isVietnamese ? "Xem mã nguồn và giấy phép" : "Source code and license"}</button></p></div></div>
  </section>;
}
