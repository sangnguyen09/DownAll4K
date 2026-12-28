<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="Biểu tượng DownAll4K">

# DownAll4K

**Tải video chất lượng cao từ YouTube, TikTok, Douyin, Bilibili và nhiều trang khác.**<br>
Miễn phí, mã nguồn mở, không cần đăng ký tài khoản.

**Tiếng Việt** · [English](README.en.md)

[![Tải cho Windows](https://img.shields.io/badge/T%E1%BA%A3i%20cho%20Windows-0078D4?style=for-the-badge)](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_x64-setup.exe)
[![Tải cho Mac chip Apple](https://img.shields.io/badge/T%E1%BA%A3i%20cho%20Mac%20chip%20Apple-111111?style=for-the-badge)](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_aarch64.dmg)
[![Tải cho Mac chip Intel](https://img.shields.io/badge/T%E1%BA%A3i%20cho%20Mac%20chip%20Intel-555555?style=for-the-badge)](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_x64.dmg)

Phiên bản 0.1.2 · Bấm nút là file tự tải về máy

<img src="assets/screenshots/app-vi.png" width="860" alt="Màn hình tải xuống của DownAll4K với danh sách video đã phân tích">

</div>

## Mục lục

- [Tính năng](#tính-năng)
- [Tải và cài đặt](#tải-và-cài-đặt)
- [Phần mềm diệt virus cảnh báo hoặc xóa ứng dụng](#phần-mềm-diệt-virus-cảnh-báo-hoặc-xóa-ứng-dụng)
- [Cách dùng](#cách-dùng)
- [Lỗi thường gặp](#lỗi-thường-gặp)
- [Hỗ trợ](#hỗ-trợ)
- [Dành cho lập trình viên](#dành-cho-lập-trình-viên)
- [Giấy phép](#giấy-phép)

## Tính năng

| | |
|---|---|
| **Nhiều nguồn** | YouTube, TikTok, Douyin, Bilibili, Facebook, Instagram, X, Pinterest, Dailymotion và [nhiều trang khác](https://github.com/yt-dlp/yt-dlp/blob/master/supportedsites.md) |
| **Tải hàng loạt** | Từng video, danh sách phát, kênh hoặc trang cá nhân; tối đa 8 video cùng lúc; tạm dừng và tải tiếp |
| **Chất lượng** | Tới 4K nếu video gốc có, kể cả video dọc; hoặc chỉ lấy âm thanh MP3 |
| **Phụ đề** | Tải phụ đề có sẵn, chọn ngôn ngữ và nhúng thẳng vào video |
| **Xử lý sau tải** | Cắt đầu và cuối, chuẩn hóa MP4, chia video dài thành nhiều phần; dùng card đồ họa nếu máy có |
| **Đặt tên file** | Theo tiêu đề, số thứ tự, kênh hoặc ngày đăng; dịch tiêu đề sang tiếng Việt, Anh, Nhật, Hàn |
| **Riêng tư** | Phiên đăng nhập được mã hóa và chỉ lưu trên máy bạn |
| **Tự cập nhật** | Ứng dụng báo khi có bản mới và cài khi bạn đồng ý; công cụ tải yt-dlp được cập nhật tự động mỗi ngày |

## Tải và cài đặt

| Máy của bạn | Bấm để tải |
|---|---|
| Windows 10 hoặc 11 (64-bit) | [**Tải file cài đặt .exe**](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_x64-setup.exe) |
| Mac chip Apple (M1, M2, M3 trở lên) | [**Tải file .dmg**](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_aarch64.dmg) |
| Mac chip Intel | [**Tải file .dmg**](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_x64.dmg) |

Không biết Mac của mình dùng chip gì? Bấm biểu tượng quả táo ở góc trên bên trái, chọn **About This Mac** rồi xem dòng **Chip** hoặc **Processor**.

### Windows

1. Mở file `.exe` vừa tải.
2. Nếu hiện bảng *Windows protected your PC*, bấm **More info**.
3. Bấm **Run anyway**.
4. Làm theo hướng dẫn trên màn hình.

### macOS

1. Mở file `.dmg` vừa tải.
2. Kéo **DownAll4K** vào thư mục **Applications**.
3. Mở DownAll4K. Lần đầu, macOS sẽ chặn ứng dụng.
4. Vào **System Settings → Privacy & Security**.
5. Kéo xuống dưới và bấm **Open Anyway**.

Các cảnh báo này xuất hiện vì bộ cài chưa có chữ ký số trả phí, là loại chứng nhận giúp Windows và macOS nhận ra nhà phát hành.

## Phần mềm diệt virus cảnh báo hoặc xóa ứng dụng

> [!WARNING]
> Một số phần mềm diệt virus có thể nhận nhầm DownAll4K, rồi chặn hoặc xóa file. Lý do là ứng dụng còn mới, chưa có chữ ký số trả phí, và đi kèm các công cụ tải tự động (yt-dlp, FFmpeg, Node.js).
>
> Hãy làm **Bước 1** trước. Chỉ thêm ngoại lệ khi chắc chắn file được tải từ trang này.

### Bước 1. Kiểm tra file có đúng bản gốc không

1. Chỉ dùng file tải từ các nút trên trang này. Không dùng file do người khác gửi hoặc tải từ trang khác.
2. Bấm chuột phải vào nút Start, chọn **Terminal** hoặc **Windows PowerShell**.
3. Dán lệnh sau rồi nhấn Enter:

   ```powershell
   Get-FileHash "$env:USERPROFILE\Downloads\DownAll4K_0.1.2_x64-setup.exe"
   ```

4. So sánh dòng **Hash** với mã `sha256` nằm cạnh tên file trong [trang phát hành](https://github.com/sangnguyen09/DownAll4K/releases/tag/v0.1.2). Chữ hoa hay chữ thường đều được.

Nếu hai mã **khác nhau**, hãy xóa file và tải lại từ trang này. Đừng mở file đó.

### Bước 2. Thêm thư mục DownAll4K vào danh sách loại trừ

Trên Windows, ứng dụng nằm trong thư mục này. Thay `TÊN_BẠN` bằng tên người dùng Windows của bạn:

```text
C:\Users\TÊN_BẠN\AppData\Local\DownAll4K
```

Để lấy đúng đường dẫn, nhấn `Windows + R`, dán `%LOCALAPPDATA%\DownAll4K` rồi nhấn Enter. Sau đó sao chép đường dẫn trên thanh địa chỉ.

Nếu file cài đặt bị xóa ngay khi vừa tải, thư mục này chưa có. Hãy lấy lại file theo hướng dẫn bên dưới, cài đặt xong rồi mới thêm loại trừ.

> [!IMPORTANT]
> Chỉ loại trừ đúng thư mục này. Đừng tắt phần mềm diệt virus, và đừng loại trừ cả ổ `C:` hay thư mục `Downloads`.

<details>
<summary><b>Windows Security (Microsoft Defender, có sẵn trong Windows)</b></summary>

**Thêm loại trừ:**

1. Mở **Windows Security** từ menu Start.
2. Chọn **Virus & threat protection**.
3. Dưới *Virus & threat protection settings*, bấm **Manage settings**.
4. Ở mục **Exclusions**, bấm **Add or remove exclusions**.
5. Bấm **Add an exclusion**, chọn **Folder** rồi chọn thư mục DownAll4K.

**Lấy lại file đã bị cách ly:**

1. Vào **Virus & threat protection → Protection history**.
2. Chọn mục có tên file của DownAll4K.
3. Bấm **Actions → Restore**.
4. Nếu file bị phát hiện lại, mở cảnh báo mới và chọn **Allow on device**.

Tài liệu của Microsoft: [loại trừ](https://support.microsoft.com/vi-vn/windows/security/threat-malware-protection/virus-and-threat-protection-in-the-windows-security-app) · [lịch sử bảo vệ](https://support.microsoft.com/vi-vn/windows/security/windows-security/protection-history-in-the-windows-security-app)

</details>

<details>
<summary><b>Kaspersky</b></summary>

**Thêm loại trừ:**

1. Mở Kaspersky và bấm biểu tượng bánh răng **Settings**.
2. Vào **Security settings → Exclusions and actions on object detection**.
3. Bấm **Manage exclusions**, rồi bấm **Add**.
4. Ở ô **File or folder**, chọn thư mục DownAll4K.
5. Để trạng thái **Active** rồi bấm **Add**.

**Lấy lại file đã bị cách ly:**

1. Mở Kaspersky và vào mục **Security**.
2. Bấm **Quarantine** ở góc trên bên phải.
3. Chọn file của DownAll4K rồi bấm **Restore**.

Tài liệu của Kaspersky: [loại trừ](https://support.kaspersky.com/kaspersky-for-windows/21.21/227390) · [khôi phục file](https://support.kaspersky.com/kaspersky-for-windows/21.21/70904)

</details>

<details>
<summary><b>Bitdefender</b></summary>

1. Bấm **Protection** ở thanh bên.
2. Ở khung **Antivirus**, bấm **Open**.
3. Mở thẻ **Settings** và bấm **Manage Exceptions**.
4. Bấm **+Add an Exception** rồi chọn thư mục DownAll4K.
5. Bật công tắc **Antivirus** và bấm **Save**.

Tài liệu của Bitdefender: [thêm ngoại lệ](https://www.bitdefender.com/consumer/support/answer/13427/)

</details>

<details>
<summary><b>Phần mềm khác (Avast, AVG, Norton, McAfee...)</b></summary>

Mở phần cài đặt và tìm mục có tên **Exclusions**, **Exceptions** hoặc **Trusted applications** (ứng dụng tin cậy). Thêm thư mục DownAll4K vào đó. Tên mục có thể khác nhau giữa các phiên bản.

</details>

### Bước 3. Báo cho chúng tôi

Gửi ảnh cảnh báo vào [nhóm Zalo hỗ trợ](https://zalo.me/g/z4r3l7nmivzo2fobuggk) để chúng tôi báo nhà sản xuất sửa. Bạn cũng có thể tự báo nhận nhầm cho [Microsoft](https://www.microsoft.com/en-us/wdsi/filesubmission).

## Cách dùng

1. Sao chép link video, danh sách phát, kênh hoặc trang cá nhân.
2. Mở mục **Tải xuống**, dán link rồi bấm **Phân tích**.
3. Chọn video và chất lượng.
4. Bấm **Thêm vào hàng đợi**.
5. Theo dõi tiến độ ở mục **Hàng đợi**.

Video được lưu vào thư mục `Downloads/DownAll4K`. Bạn đổi được ở ô **Thư mục lưu**.

### Trang yêu cầu đăng nhập

Bước này cần máy đã cài Google Chrome hoặc Microsoft Edge.

1. Vào **Profile trình duyệt** và bấm **Mở trình duyệt**.
2. Đăng nhập trang bạn cần, ví dụ Douyin.
3. Đóng hẳn trình duyệt đó để ứng dụng lưu đăng nhập. Trên Mac, bấm `Cmd + Q`.
4. Quay lại **Tải xuống** và phân tích link.

> [!NOTE]
> Tải quá nhiều bằng tài khoản thật có thể khiến trang đó hạn chế tài khoản của bạn.

## Lỗi thường gặp

| Hiện tượng | Cách xử lý |
|---|---|
| Không tìm thấy trình duyệt | Cài [Google Chrome](https://www.google.com/chrome/) rồi thử lại |
| Cửa sổ trình duyệt của profile đang mở | Đóng hẳn cửa sổ trình duyệt đã mở từ DownAll4K |
| Một trang đang tải được bỗng báo lỗi | Vào **Cài đặt → Công cụ** và bấm **Kiểm tra bản mới** để cập nhật yt-dlp |
| Trang tạm từ chối yêu cầu | Chờ vài phút, hoặc đăng nhập trang đó trong **Profile trình duyệt** |
| Trang cá nhân Douyin chỉ hiện vài video | Đăng nhập Douyin trong **Profile trình duyệt** rồi phân tích lại |
| Ứng dụng biến mất hoặc không mở được | Xem [phần mềm diệt virus](#phần-mềm-diệt-virus-cảnh-báo-hoặc-xóa-ứng-dụng) |

## Hỗ trợ

| Kênh | Liên hệ |
|---|---|
| Nhóm Zalo | [Tham gia nhóm hỗ trợ](https://zalo.me/g/z4r3l7nmivzo2fobuggk) |
| Zalo | [0985 026 855](https://zalo.me/0985026855) |
| Facebook | [Cộng đồng NTS Gen AI](https://www.facebook.com/groups/6308934275831978) |
| Website | [ntsgenai.com](https://ntsgenai.com) |
| Báo lỗi | [GitHub Issues](https://github.com/sangnguyen09/DownAll4K/issues) |

Khi báo lỗi, hãy gửi kèm ảnh màn hình, phiên bản ứng dụng và link đang tải.

## Dành cho lập trình viên

Cần [Node.js 22+](https://nodejs.org), [Rust](https://rustup.rs) và [các gói Tauri yêu cầu](https://tauri.app/start/prerequisites/).

```sh
npm ci
npm run tools        # tải yt-dlp, FFmpeg, Node.js và kiểm tra mã SHA-256
npm run tauri dev    # chạy thử
npm run tauri build  # tạo bộ cài
```

Kiểm tra trước khi gửi thay đổi:

```sh
npm test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
```

| Thư mục | Nội dung |
|---|---|
| `src/` | Giao diện React |
| `src-tauri/` | Phần lõi Rust: hàng đợi, xử lý video, lưu trữ |
| `helper/` | Mở Chrome hoặc Edge để đăng nhập và đọc trang Douyin |
| `src-tauri/src/tool_update.rs` | Tải bản yt-dlp mới từ GitHub, kiểm tra mã SHA-256 rồi mới dùng |
| `scripts/fetch-tools.mjs` | Phiên bản và mã kiểm tra của các công cụ đi kèm |

## Giấy phép

DownAll4K © 2026 [NTS Gen AI](https://ntsgenai.com), phát hành theo [AGPL-3.0](LICENSE) kèm [điều khoản bổ sung](NOTICE.md). Bản sửa đổi phải:

- giữ dòng ghi công NTS Gen AI;
- ghi rõ là bản đã sửa;
- công khai mã nguồn;
- dùng tên và logo riêng, không dùng tên hay logo DownAll4K và NTS Gen AI.

Chỉ tải nội dung bạn sở hữu hoặc được phép tải. Ứng dụng không hỗ trợ vượt DRM, tức công nghệ khóa bản quyền của các dịch vụ trả phí.

<sub>Video trong ảnh minh họa: [phim mở của Blender](https://studio.blender.org/films/), giấy phép CC BY.</sub>
