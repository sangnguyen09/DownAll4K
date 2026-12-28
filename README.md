<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt="DownAll4K"></p>

# DownAll4K

Trình tải video cho Windows và macOS, miễn phí và mã nguồn mở, do [NTS Gen AI](https://ntsgenai.com) phát triển.
*[English below](#english)*

- Tải từ YouTube, TikTok, Douyin, Bilibili, Facebook, Instagram, X, Pinterest và [nhiều trang khác](https://github.com/yt-dlp/yt-dlp/blob/master/supportedsites.md).
- Tải từng video, danh sách phát, kênh hoặc trang cá nhân; tạm dừng và tải tiếp.
- Chọn chất lượng tới 4K, kể cả video dọc; tách MP3; tải và nhúng phụ đề.
- Cắt đầu/cuối, chuẩn hóa MP4, chia nhỏ video dài.
- Đăng nhập các trang bằng Chrome hoặc Edge có sẵn trên máy. Phiên đăng nhập được mã hóa và chỉ lưu trên máy bạn.

## Cài đặt

1. Mở trang [Releases](https://github.com/sangnguyen09/DownAll4K/releases/latest).
2. Tải file phù hợp:
   - Windows: file `.exe`
   - Mac chip Apple (M1 trở lên): file `aarch64.dmg`
   - Mac chip Intel: file `x64.dmg`
3. Mở file vừa tải và làm theo hướng dẫn.

Bộ cài chưa mua chữ ký số nên hệ điều hành sẽ cảnh báo ở lần đầu:

- **Windows:** chọn *More info* rồi *Run anyway*.
- **macOS:** mở *System Settings → Privacy & Security*, kéo xuống và chọn *Open Anyway*.

Chỉ tải bộ cài từ trang Releases ở trên.

## Trang yêu cầu đăng nhập

1. Mở mục **Profile trình duyệt** và bấm **Mở trình duyệt**.
2. Đăng nhập trang bạn cần, ví dụ Douyin hoặc YouTube.
3. Đóng hẳn trình duyệt (trên Mac bấm `Cmd+Q`) để ứng dụng lưu phiên đăng nhập.
4. Quay lại mục **Tải xuống** và phân tích link.

Douyin chỉ cho khách xem trang đầu của một trang cá nhân hoặc bộ sưu tập, nên cần đăng nhập để quét đủ.
Tải nhiều bằng tài khoản thật có thể khiến trang đó hạn chế tài khoản của bạn.

## Tự dựng từ mã nguồn

Cần [Node.js 22+](https://nodejs.org), [Rust](https://rustup.rs) và [các gói Tauri yêu cầu](https://tauri.app/start/prerequisites/).

```sh
npm ci
npm run tools        # tải yt-dlp, FFmpeg, Node.js và kiểm tra mã SHA-256
npm run tauri dev    # chạy thử
npm run tauri build  # tạo bộ cài
```

Kiểm tra: `npm test`, `npm run build` và `cargo test --manifest-path src-tauri/Cargo.toml`.

| Thư mục | Nội dung |
|---|---|
| `src/` | Giao diện React |
| `src-tauri/` | Phần lõi Rust: hàng đợi, xử lý video, lưu trữ |
| `helper/` | Mở Chrome/Edge để đăng nhập và đọc trang Douyin |
| `scripts/fetch-tools.mjs` | Phiên bản và mã kiểm tra của các công cụ đi kèm |

## Giấy phép

[AGPL-3.0](LICENSE) kèm [điều khoản bổ sung](NOTICE.md): bản sửa đổi phải giữ dòng ghi công NTS Gen AI, phải ghi rõ
là bản đã sửa, phải công khai mã nguồn, và không được dùng tên hay logo DownAll4K, NTS Gen AI.

Chỉ tải nội dung bạn sở hữu hoặc được phép tải. Ứng dụng không hỗ trợ vượt DRM.

## English

DownAll4K is a free, open-source video downloader for Windows and macOS by [NTS Gen AI](https://ntsgenai.com), powered by
yt-dlp and FFmpeg. Get the installer from [Releases](https://github.com/sangnguyen09/DownAll4K/releases/latest). The
installers are not code-signed yet, so Windows and macOS warn on first launch.

For sites that need an account, open a profile under **Browser profiles**, sign in with your own Chrome or Edge, and
close the browser completely. Sign-ins are encrypted and stay on your computer.

To build it, install Node.js 22+ and Rust, then run `npm ci`, `npm run tools` and `npm run tauri build`.

Licensed under [AGPL-3.0](LICENSE) with [additional terms](NOTICE.md): modified versions must keep the NTS Gen AI credit,
be marked as modified, publish their source, and use their own name and logo.
