# CourseFlow

CourseFlow đưa hạn nộp Assignment chưa hoàn thành từ Courses HCMUS vào một danh sách và lịch trên web. Extension Chrome/Brave đọc Courses bằng phiên sinh viên hiện tại. Supabase quản lý đăng nhập Google, thiết bị đã ghép, dữ liệu deadline và lịch gửi Web Push.

Pilot hỗ trợ Assignment cá nhân. Nhóm hoặc trạng thái không nhận diện được sẽ được giữ để xem lại. Quiz thuộc phạm vi tiếp theo, chờ mẫu thực tế trên Courses. [Kết quả khảo sát](docs/feasibility-report.md)

Bản pilot chạy tại [CourseFlow HCMUS](https://courseflow-hcmus-pilot.vercel.app) chỉ dành cho tài khoản thử nghiệm của tác giả. **Muốn dùng, hãy tự dựng bản riêng** theo hướng dẫn bên dưới: một project Supabase, một project Vercel và extension build với địa chỉ của bạn. Extension cài qua **Load unpacked**.

## Extension làm gì

- Đồng bộ nền mỗi 15, 30 hoặc 60 phút (chọn trên web) khi trình duyệt đang chạy, dùng phiên Courses sẵn có.
- Khi bạn mở web CourseFlow mà phiên Courses đã hết hạn, extension thử đăng nhập lại bằng Microsoft trong một tab nền. Nếu cần bạn thao tác thì hiện thông báo.
- Báo ngay khi có assignment mới (luôn bật, từ lần đồng bộ thứ hai; từ 4 bài mới trở lên gộp thành một thông báo).
- Nhắc deadline bằng thông báo của trình duyệt theo mốc đặt ở **Cài đặt → Nhắc hạn**, không cần mở web.

## Chạy cục bộ

Cần Node.js 24 hoặc mới hơn cùng pnpm 12. Nếu chưa cài pnpm, có thể chạy các lệnh dưới đây qua `npx --yes pnpm@12.21.0`.

```sh
pnpm install --frozen-lockfile
pnpm check
pnpm test
pnpm build
pnpm dev
```

Website mặc định chạy ở `http://localhost:3000`. Landing page, privacy page và Web App Manifest chạy được ngay. Đăng nhập và đồng bộ cần cấu hình Supabase.

1. Tạo project Supabase. Áp dụng **tất cả** migration trong [supabase/migrations](supabase/migrations) theo thứ tự tên file (bằng `supabase db push` hoặc dán lần lượt vào SQL Editor).
2. Trong Supabase Auth bật Google. Trong Google Cloud khai báo callback do Supabase cung cấp, dạng `https://<project>.supabase.co/auth/v1/callback`. Trong Supabase Auth Redirect URLs cho phép `http://localhost:3000/auth/callback` hoặc callback HTTPS của website đã deploy.
3. Sao chép [mẫu web](apps/web/.env.example) sang `apps/web/.env.local` và [mẫu extension](apps/extension/.env.example) sang `apps/extension/.env.local`. Điền URL project, publishable key và URL website tương ứng. Dùng API key dành cho client. `WXT_COURSEFLOW_URL` phải đúng origin web của bạn (ví dụ `https://ten-cua-ban.vercel.app`), vì extension chỉ lắng nghe trang này; đổi giá trị thì build lại extension.
4. Chạy `pnpm --filter @courseflow/extension build`. Trong `chrome://extensions` hoặc `brave://extensions`, bật Developer mode và tải `apps/extension/.output/chrome-mv3` bằng **Load unpacked**.
5. Đăng nhập CourseFlow bằng Google, tạo mã ghép nối và dán vào popup. Đăng nhập Courses HCMUS trong cùng hồ sơ trình duyệt. Bấm **Đồng bộ ngay** sau khi ghép, hoặc đợi extension chạy tự động.

## Deploy

- **Supabase** — chạy `supabase link --project-ref <ref>`, `supabase db push --remote` và `supabase functions deploy --remote --use-api` với một project pilot. Cấu hình OAuth trên Dashboard Supabase cho URL website thực tế.
- **Vercel** — chọn `apps/web` làm Root Directory và pnpm làm package manager. Thiết lập biến trong `apps/web/.env.example` cho môi trường tương ứng. Đặt `NEXT_PUBLIC_SITE_URL` là origin HTTPS của môi trường. [apps/web/vercel.json](apps/web/vercel.json) đặt vùng chạy hàm là `sin1` (Singapore) để gần database; hãy đổi cho khớp vùng Supabase của bạn, nếu không mỗi lần chuyển trang sẽ bị trễ. Khi deploy bằng CLI, thêm `--regions <vùng>`.
- **Chrome Web Store** — build với đúng địa chỉ website và Supabase rồi chạy `pnpm --filter @courseflow/extension zip`. Chỉ định URL bản phát hành trong `NEXT_PUBLIC_EXTENSION_URL` khi đã có listing. Trước khi công bố rộng rãi, đối chiếu điều khoản sử dụng Courses và chính sách dữ liệu của Chrome Web Store. Có thể dùng bản unpacked để thử pilot.

[Supabase Google Auth](https://supabase.com/docs/guides/auth/social-login/auth-google) · [Vercel Monorepos](https://vercel.com/docs/monorepos) · [WXT Publishing](https://wxt.dev/guide/essentials/publishing)

### Web Push

Tạo cặp VAPID dành riêng cho project. Trong Supabase Edge Function secrets, đặt `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY`, `VAPID_SUBJECT` và `COURSEFLOW_CRON_SECRET`. Web chỉ dùng public key qua `NEXT_PUBLIC_VAPID_PUBLIC_KEY`. Trong Vault, thêm `courseflow_project_url` và `courseflow_cron_key` khớp secret của worker, bật nếu cần các extension `pg_cron` và `pg_net` rồi chạy [script lịch gửi](supabase/schedule-reminders.sql).

Người dùng cần bật nhắc hạn và đăng ký từng thiết bị. Worker chỉ chọn deadline có trạng thái đã xác minh, đồng bộ thành công trong khoảng hai chu kỳ cộng 5 phút và kiểm tra lại ngay trước khi gửi. Trên iOS, Web Push cần mở từ ứng dụng đã thêm vào Màn hình chính. [Apple Web Push](https://developer.apple.com/documentation/usernotifications/sending-web-push-notifications-in-web-apps-and-browsers)

## Kiểm tra và giới hạn của pilot

- `pnpm test` kiểm tra phân loại Assignment, canonical URL và hành vi PoC khi gặp dữ liệu thiếu. `pnpm test:browser` kiểm tra landing, trạng thái thiếu cấu hình và các tài sản PWA sau khi cài Chromium bằng `pnpm exec playwright install chromium`. [SQL assertions](supabase/tests/pilot.sql) chạy trong PostgreSQL thử nghiệm sau khi cài migrations, gồm RLS giữa hai tài khoản, khả năng thu hồi, idempotency và chống gửi trùng.
- Collector tìm ứng viên trong tháng trước, tháng này và tháng kế tiếp. Assignment đã biết được kiểm tra lại bằng URL trong giới hạn của một lượt. Bản pilot chưa xác minh ngày riêng bị ghi đè. Khi hạn xung đột hoặc phát hiện gia hạn chưa thể chuẩn hóa, dữ liệu cũ được giữ lại và trạng thái báo đồng bộ một phần.
- Trình duyệt phải đang chạy và có phiên Moodle hợp lệ để lấy dữ liệu mới. Website trên điện thoại đọc bản dữ liệu đồng bộ gần nhất từ Supabase.
- Dữ liệu thật, tài khoản và khóa triển khai nằm ngoài repository. [Khảo sát](docs/discovery.md) · [Tích hợp Moodle](docs/moodle-integration.md) · [Thiết kế pilot](docs/assignment-pilot.md)
