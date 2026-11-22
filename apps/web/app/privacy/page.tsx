import Link from 'next/link';
import { Brand } from '../../components/brand';

export default async function Privacy({ searchParams }: { searchParams: Promise<{ section?: string }> }) {
  const { section } = await searchParams;
  const panel = section === 'devices' || section === 'english' ? section : 'data';
  return <div className="public-screen privacy-screen content-width">
    <header className="landing-nav"><Brand /></header>
    <main className="public-main">
      <nav className="view-switch" aria-label="Mục quyền riêng tư">
        <Link href="/privacy" aria-current={panel === 'data' ? 'page' : undefined}>Dữ liệu</Link>
        <Link href="/privacy?section=devices" aria-current={panel === 'devices' ? 'page' : undefined}>Thiết bị và thông báo</Link>
        <Link href="/privacy?section=english" aria-current={panel === 'english' ? 'page' : undefined}>English</Link>
      </nav>
      <article className="public-panel policy">
        <h1>{panel === 'english' ? 'Privacy' : 'Quyền riêng tư'}</h1>
        {panel === 'data' && <>
          <h2>Dữ liệu CourseFlow sử dụng</h2>
          <p>CourseFlow dùng Supabase Auth để đăng nhập Google. Ứng dụng lưu môn, bài tập, hạn, liên kết, trạng thái, thời điểm đồng bộ và thiết lập của bạn. Mã kiểm tra từ ID Moodle giúp tránh đồng bộ nhầm tài khoản.</p>
          <p>Mật khẩu, cookie và sesskey Moodle ở trong trình duyệt. CourseFlow không lưu điểm, nội dung bài nộp hoặc dữ liệu telemetry.</p>
          <p>Khi bạn xóa một hạn nộp khỏi CourseFlow, ứng dụng chỉ giữ ID để lần đồng bộ sau bỏ qua bài đó.</p>
        </>}
        {panel === 'devices' && <>
          <h2>Thiết bị và thông báo</h2>
          <p>Khi bạn bật Web Push, Supabase lưu endpoint đăng ký và khóa công khai của trình duyệt để gửi thông báo đến thiết bị.</p>
          <p>Vào Cài đặt để ngắt extension, hủy đăng ký thông báo hoặc xóa tài khoản và dữ liệu liên quan.</p>
        </>}
        {panel === 'english' && <div lang="en">
          <h2>Account and storage</h2>
          <p>CourseFlow uses Google sign-in via Supabase and stores the assignment information needed for sync. Moodle credentials stay in your browser.</p>
          <p>CourseFlow keeps the ID of each removed deadline so it stays removed after syncing. In Settings you can revoke an extension, unregister push notifications or delete your account and its associated records.</p>
        </div>}
      </article>
    </main>
  </div>;
}
