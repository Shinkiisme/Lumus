# Lumus trên Flatpak

Gói chạy trong sandbox trên mọi bản Linux, kèm sẵn WebKitGTK (từ runtime GNOME), Poppler (`pdftotext`, `pdftoppm`) và Tesseract với dữ liệu tiếng Việt, tiếng Anh. Máy không cần cài thêm gói nào.

## Quyền (finish-args)

| Quyền | Lý do |
| --- | --- |
| `--socket=wayland`, `--socket=fallback-x11` | Cửa sổ; X11 chỉ khi không có Wayland. |
| `--share=ipc` | Bộ nhớ chung cho X11 và cửa sổ WebKit. |
| `--device=dri` | Vẽ bằng GPU (Vulkan/GL) cho cửa sổ và Portal. |
| `--share=network` | Gọi Courses, trang trường, Google Calendar. |
| `--talk-name=org.freedesktop.Notifications` | Popup nhắc hạn gửi thẳng tới daemon thông báo để bấm vào mở được Lumus (portal Notification chưa đủ cho việc này). |
| `--own-name=io.lumus.Login` | Lần đăng nhập đang chờ giữ tên D-Bus này, trùng tên bản tar.gz dùng. Nhờ vậy mã đăng nhập từ trình duyệt tới đúng Lumus đang chờ dù máy cài cả hai bản. |

Không có `--filesystem=*`. Đăng nhập lưu qua portal Secret (tệp riêng 0600 trong `~/.var/app/io.github.Shinkiisme.Lumus` nếu không có), chọn tệp nộp bài qua portal FileChooser (`rfd`), mở liên kết và PDF qua portal OpenURI (GIO tự dùng trong sandbox), nhắc hạn nền qua portal Background (`RequestBackground` với `autostart` và `lumus --remind-loop`).

## Khác bản thường

- Liên kết đăng nhập `lumus://` và `moodlemobile://` do tệp desktop đã xuất (`MimeType`) nhận; Lumus không đăng ký thêm lúc chạy. Bản đó chuyển liên kết qua D-Bus tới `io.lumus.Login`, nên nếu bản tar.gz đang giữ liên kết thì mã vẫn tới được bản Flatpak, và ngược lại. Lần đầu trình duyệt có thể hỏi mở bằng ứng dụng nào, hãy chọn Lumus.
- Ẩn nút Gỡ Lumus: Flatpak lo việc gỡ (`flatpak uninstall --delete-data io.github.Shinkiisme.Lumus`). Mục Tự kiểm tra bản mới vẫn bật, vì cài từ file `.flatpak` thì Flatpak không tự cập nhật.
- Ổ cắm và khoá nằm ở `$XDG_RUNTIME_DIR/app/io.github.Shinkiisme.Lumus`, thư mục duy nhất các lần chạy của cùng một gói dùng chung.
- Cấu hình MCP trong Cài đặt dùng `flatpak run io.github.Shinkiisme.Lumus --mcp`.
- Bản dựng trên Flathub không có khoá OAuth, nên Google Calendar bị ẩn.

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

Tạo bản `.flatpak` để chia sẻ: thêm `--repo=repo` rồi `flatpak build-bundle repo Lumus-Linux.flatpak io.github.Shinkiisme.Lumus`. CI làm việc này trong `.github/workflows/flatpak.yml` và đính kèm vào bản phát hành.

## Đăng lên Flathub (chưa làm)

1. Đẩy tag phát hành, rồi trong manifest đổi nguồn `lumus` từ `type: dir` sang `type: git` với `url` và `tag`/`commit` của tag đó, `path` thành thư mục `apps/desktop` (Flathub cần nguồn tải được, không dùng đường dẫn máy).
2. Chạy lại `./generate-sources.sh` với `Cargo.lock` của tag, kiểm tra `flatpak-builder-lint` (hai lệnh trên) và `--no-lint` không còn lỗi.
3. Fork `https://github.com/flathub/flathub`, tạo nhánh từ `new-pr`, thêm `io.github.Shinkiisme.Lumus.yml`, `cargo-sources.json` (metainfo và desktop lấy từ kho nguồn), mở PR vào nhánh `new-pr` theo <https://docs.flathub.org/docs/for-app-authors/submission>.
4. Xác minh id: đăng nhập Flathub bằng tài khoản GitHub sở hữu repo `Shinkiisme/Lumus`, vào Developer Portal, chọn app, bấm Verification. Id theo GitHub nên không cần tên miền. Chỉ bản Flatpak dùng id này; bản tar.gz, Windows và macOS vẫn là `io.lumus.Desktop` (xem `app_id()` trong `src/main.rs`).
5. Giải thích với người duyệt vì sao cần `--talk-name=org.freedesktop.Notifications` và `--share=network`.
