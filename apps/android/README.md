# Lumus cho Android

Ứng dụng Compose (`app/`) trên lõi Rust (`core/`, UniFFI) dùng chung mã với bản desktop.

## Bản phát hành có chữ ký

Tạo tệp properties ngoài repo với `storeFile`, `storePassword`, `keyAlias`, `keyPassword`, rồi:

```sh
export JAVA_HOME=/opt/android-studio/jbr
LUMUS_KEYSTORE_PROPERTIES=/đường/dẫn/keystore.properties ./gradlew assembleRelease
```

Không đặt biến này thì bản release không ký (tệp `-unsigned.apk`); bản debug không bị ảnh hưởng.
Kết quả ở `app/build/outputs/apk/release/`: `lumus-android-<phiên bản>-arm64-v8a.apk` và `-x86_64.apk`
(versionCode = gốc × 10 + 1 hoặc 2). Kiểm tra bằng `apksigner verify`.

Đăng tải hai tệp này lên GitHub Release. Ứng dụng nhận ra bản Android qua tên tệp
`lumus-android-<phiên bản>-arm64-v8a.apk` khi kiểm tra bản mới. Khi tạo bản phát hành Android
riêng (tag `android-v…`), truyền `--latest=false` (ví dụ `gh release create android-v0.1.0 --latest=false …`)
để `/releases/latest` vẫn trỏ tới bản phát hành đầy đủ cho `install.sh` và `install-macos.sh`.

Đăng nhập Google (Lịch) cần SHA-1 của khoá phát hành (`keytool -list -v -keystore …`)
được đăng ký thành OAuth client loại Android trong Google Cloud, cùng package `io.lumus.android`.

Bản release bật R8 (`app/proguard-rules.pro` giữ JNA, UniFFI và Tesseract).
