# Lumus trên Flatpak

Gói chạy trong sandbox trên mọi bản Linux, kèm sẵn WebKitGTK (từ runtime GNOME), Poppler (`pdftotext`, `pdftoppm`) và Tesseract với dữ liệu tiếng Việt, tiếng Anh. Máy không cần cài thêm gói nào.

## Cài từ kho Lumus

Mở [Lumus.flatpakref](https://shinkiisme.github.io/Lumus/Lumus.flatpakref) bằng trình quản lý phần mềm hoặc chạy

```sh
flatpak install --user https://shinkiisme.github.io/Lumus/Lumus.flatpakref
```

Nếu đã cài tệp rời từ bản 0.8.2 trở về trước, đóng Lumus rồi chuyển nguồn một lần. Hai lệnh này áp dụng cho bản cài theo người dùng và giữ dữ liệu trong `~/.var/app/io.github.Shinkiisme.Lumus`.

```sh
flatpak remote-add --user --if-not-exists lumus https://shinkiisme.github.io/Lumus/Lumus.flatpakrepo
flatpak install --user --reinstall lumus io.github.Shinkiisme.Lumus
```

Cập nhật bằng trình quản lý phần mềm hoặc `flatpak update --user io.github.Shinkiisme.Lumus`. Từ bản sau 0.8.2, nút **Cập nhật** trong Lumus gọi cổng cập nhật Flatpak. Nếu bản mới cần quyền bổ sung, hãy cập nhật bằng công cụ hệ thống. Mở lại Lumus để dùng bản mới.

## Quyền (finish-args)

| Quyền | Lý do |
| --- | --- |
| `--socket=wayland`, `--socket=fallback-x11` | Cửa sổ; X11 chỉ khi không có Wayland. |
| `--share=ipc` | Bộ nhớ chung cho X11 và cửa sổ WebKit. |
| `--device=dri` | Vẽ bằng GPU (Vulkan/GL) cho cửa sổ và Portal. |
| `--socket=pulseaudio` | Micro khi bạn bấm nút nói. |
| `--share=network` | Gọi Courses, trang trường, Google Calendar. |
| `--talk-name=org.freedesktop.Notifications` | Popup nhắc hạn gửi thẳng tới daemon thông báo để bấm vào mở được Lumus (portal Notification chưa đủ cho việc này). |
| `--own-name=io.lumus.Login` | Lần đăng nhập đang chờ giữ tên D-Bus này, trùng tên bản tar.gz dùng. Nhờ vậy mã đăng nhập từ trình duyệt tới đúng Lumus đang chờ dù máy cài cả hai bản. |

Không có `--filesystem=*`. Đăng nhập lưu qua portal Secret (tệp riêng 0600 trong `~/.var/app/io.github.Shinkiisme.Lumus` nếu không có), chọn tệp nộp bài qua portal FileChooser (`rfd`), mở liên kết và PDF qua portal OpenURI (GIO tự dùng trong sandbox), nhắc hạn nền qua portal Background (`RequestBackground` với `autostart` và `lumus --remind-loop`).

## Khác bản thường

- Liên kết đăng nhập `lumus://` và `moodlemobile://` do tệp desktop đã xuất (`MimeType`) nhận; Lumus không đăng ký thêm lúc chạy. Bản đó chuyển liên kết qua D-Bus tới `io.lumus.Login`, nên nếu bản tar.gz đang giữ liên kết thì mã vẫn tới được bản Flatpak, và ngược lại. Lần đầu trình duyệt có thể hỏi mở bằng ứng dụng nào, hãy chọn Lumus.
- Không có **Lịch trên màn hình nền**.
- Ẩn nút Gỡ Lumus: Flatpak lo việc gỡ (`flatpak uninstall --delete-data io.github.Shinkiisme.Lumus`). Chỉ dùng `--delete-data` khi muốn xóa dữ liệu.
- Ổ cắm và khoá nằm ở `$XDG_RUNTIME_DIR/app/io.github.Shinkiisme.Lumus`, thư mục duy nhất các lần chạy của cùng một gói dùng chung.
- Cấu hình MCP trong Cài đặt dùng `flatpak run io.github.Shinkiisme.Lumus --mcp`.
- Có Google Calendar khi CI dựng với secret `GOOGLE_CLIENT_ID` và `GOOGLE_CLIENT_SECRET`; dựng trên máy không có khoá thì mục này bị ẩn.

## Dựng thử

```sh
flatpak install --user -y flathub org.flatpak.Builder org.gnome.Sdk//51 org.gnome.Platform//51 org.freedesktop.Sdk.Extension.rust-stable//26.08
cd apps/desktop/flatpak
flatpak run org.flatpak.Builder --user --install --force-clean --install-deps-from=flathub build io.github.Shinkiisme.Lumus.yml
flatpak run io.github.Shinkiisme.Lumus
```

Đổi phụ thuộc Cargo thì chạy lại `./generate-sources.sh` để cập nhật `cargo-sources.json`. Kiểm tra metainfo:

```sh
flatpak run --command=flatpak-builder-lint org.flatpak.Builder appstream io.github.Shinkiisme.Lumus.metainfo.xml
flatpak run --command=flatpak-builder-lint org.flatpak.Builder manifest io.github.Shinkiisme.Lumus.yml
```

Tạo bản `.flatpak` để chia sẻ: thêm `--repo=repo` rồi `flatpak build-bundle repo Lumus-Linux.flatpak io.github.Shinkiisme.Lumus`. Khi phát hành, `.github/workflows/release.yml` dùng `scripts/flatpak-repo.sh` để ký commit và danh mục, nhúng địa chỉ kho và khóa công khai vào gói, rồi cập nhật nhánh `gh-pages`. Giữ khóa ký tương ứng với `lumus.gpg` trong secret `FLATPAK_SIGNING_KEY` để bản cài hiện tại tiếp tục xác minh được các bản mới.

## Flathub

Lumus không đăng lên Flathub. Bản Flatpak phát hành qua kho Lumus ở trên và dưới dạng tệp `Lumus-Linux.flatpak` trên trang Releases. Lumus tự báo khi có bản mới.
