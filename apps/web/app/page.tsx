import Link from 'next/link';
import { ArrowRight, BellRing, CalendarClock, Puzzle, RefreshCw, ShieldCheck, Smartphone } from 'lucide-react';
import { cookies } from 'next/headers';
import { Brand } from '../components/brand';
import { coursesUrl, supabaseConfig } from '../lib/config';
import { signIn } from './actions';

export default async function Home({ searchParams }: { searchParams: Promise<{ auth?: string; info?: string }> }) {
  const [{ auth, info }, jar] = await Promise.all([searchParams, cookies()]);
  const en = jar.get('cf-language')?.value === 'en';
  const panel = info === 'setup' || info === 'faq' ? info : 'overview';
  const panels = [
    ['overview', '/', en ? 'Overview' : 'Tổng quan'],
    ['setup', '/?info=setup', en ? 'Setup' : 'Kết nối'],
    ['faq', '/?info=faq', en ? 'Questions' : 'Câu hỏi'],
  ];
  const steps = en ? [
    ['Sign in to Courses', 'Use your existing university login in Chrome or Brave.'],
    ['Pair the extension', 'Generate a one-time code in CourseFlow and paste it into the extension.'],
    ['Check your deadlines', 'Open the list or calendar on any device signed into CourseFlow.'],
  ] : [
    ['Đăng nhập Courses', 'Dùng tài khoản trường trên Chrome hoặc Brave.'],
    ['Ghép nối extension', 'Tạo mã trong CourseFlow rồi dán vào extension.'],
    ['Xem bài cần nộp', 'Mở danh sách hoặc lịch trên thiết bị đã đăng nhập.'],
  ];
  const previewItems = en ? [
    { color: 3, title: 'Lab 04 · Process Scheduling', course: 'Operating Systems', tag: '4h left', urgency: 'urgent' },
    { color: 1, title: 'Assignment 02 · ER Diagram', course: 'Database Systems', tag: '2d left', urgency: 'soon' },
    { color: 4, title: 'Homework 05 · Dynamic Programming', course: 'Algorithms', tag: '6d left', urgency: 'normal' },
  ] : [
    { color: 3, title: 'Lab 04 · Lập lịch tiến trình', course: 'Hệ điều hành', tag: 'Còn 4 giờ', urgency: 'urgent' },
    { color: 1, title: 'Assignment 02 · Sơ đồ ER', course: 'Cơ sở dữ liệu', tag: 'Còn 2 ngày', urgency: 'soon' },
    { color: 4, title: 'Bài tập 05 · Quy hoạch động', course: 'Giải thuật', tag: 'Còn 6 ngày', urgency: 'normal' },
  ];

  return (
    <div className="landing public-screen">
      <header className="landing-nav content-width">
        <Brand />
        <Link href="/dashboard" className="button subtle">{en ? 'Open app' : 'Mở ứng dụng'} <ArrowRight size={16} /></Link>
      </header>
      <main className="public-main content-width">
        <nav className="view-switch" aria-label={en ? 'Information' : 'Thông tin'}>
          {panels.map(([id, href, label]) => <Link key={id} href={href} aria-current={panel === id ? 'page' : undefined}>{label}</Link>)}
        </nav>
        {panel === 'overview' && <section className="hero">
          <div className="hero-layout">
            <div>
              <span className="hero-badge"><i aria-hidden="true" />{en ? 'HCMUS Courses · Pilot' : 'Courses HCMUS · Bản thử nghiệm'}</span>
              <h1>
                {en
                  ? <>Your Courses deadlines, <span className="hero-gradient">together.</span></>
                  : <>Mọi hạn nộp Courses, <span className="hero-gradient">gọn một chỗ.</span></>}
              </h1>
              <div className="hero-bottom">
                <p>{en ? 'CourseFlow syncs unfinished HCMUS assignments, including overdue work, into a list and calendar you can check on your phone.' : 'CourseFlow tự đồng bộ Assignment còn cần làm từ Courses HCMUS vào danh sách và lịch, kể cả khi bạn xem trên điện thoại.'}</p>
                <div className="hero-cta-row">
                  {supabaseConfig
                    ? <form action={signIn}><button className="button primary">{en ? 'Get started with Google' : 'Bắt đầu với Google'} <ArrowRight size={18} /></button></form>
                    : <Link className="button primary" href="/dashboard">{en ? 'Open CourseFlow' : 'Mở CourseFlow'} <ArrowRight size={18} /></Link>}
                  <Link className="button subtle" href="/?info=setup">{en ? 'How it works' : 'Xem cách kết nối'}</Link>
                </div>
                <div className="hero-chips" aria-hidden="true">
                  <span className="hero-chip"><RefreshCw size={12} />{en ? 'Background sync' : 'Đồng bộ nền'}</span>
                  <span className="hero-chip"><BellRing size={12} />{en ? 'Web Push alerts' : 'Nhắc hạn Web Push'}</span>
                  <span className="hero-chip"><Smartphone size={12} />{en ? 'Mobile PWA' : 'Tối ưu di động'}</span>
                </div>
              </div>
            </div>
            <aside className="hero-preview" aria-hidden="true">
              <div className="preview-chrome">
                <span className="preview-dots"><i /><i /><i /></span>
                <span>courseflow · dashboard</span>
                <span className="preview-pill"><i />{en ? 'Synced' : 'Đã kết nối'}</span>
              </div>
              <div className="preview-stats">
                <div className="preview-stat"><strong>6</strong><small>{en ? 'Active' : 'Đang mở'}</small></div>
                <div className="preview-stat is-urgent"><strong>1</strong><small>{en ? 'Due < 24h' : 'Gấp 24h'}</small></div>
                <div className="preview-stat"><strong>3</strong><small>{en ? 'This week' : 'Tuần này'}</small></div>
              </div>
              {previewItems.map((item) => (
                <div key={item.title} className="preview-card" data-color={item.color}>
                  <div>
                    <strong>{item.title}</strong>
                    <small>{item.course}</small>
                  </div>
                  <span className={'preview-tag ' + item.urgency}>{item.tag}</span>
                </div>
              ))}
            </aside>
          </div>
          {auth && <p className="notice" role="alert">{en ? 'Unable to sign in with Google. Try again.' : 'Chưa đăng nhập được Google. Hãy thử lại.'}</p>}
          <div className="flow-board" aria-label={en ? 'How deadlines sync' : 'Luồng đồng bộ deadline'}>
            <a href={coursesUrl} target="_blank" rel="noreferrer">
              <span className="flow-icon"><CalendarClock size={20} /></span>
              <span><strong>Courses</strong><small>{en ? 'Assignment deadlines' : 'Hạn Assignment'}</small></span>
            </a>
            <Link href="/?info=setup">
              <span className="flow-icon"><Puzzle size={20} /></span>
              <span><strong>Extension</strong><small>{en ? 'Checks submissions' : 'Kiểm tra trạng thái nộp'}</small></span>
            </Link>
            <Link href="/dashboard">
              <span className="flow-icon"><ShieldCheck size={20} /></span>
              <span><strong>CourseFlow</strong><small>{en ? 'Your deadline list' : 'Danh sách hạn nộp'}</small></span>
            </Link>
          </div>
        </section>}
        {panel === 'setup' && <section className="how-layout public-panel">
          <div>
            <h1>{en ? 'Connect once' : 'Kết nối một lần'}</h1>
            <p>{en ? 'The extension uses your existing Courses session. Moodle credentials stay in your browser.' : 'Extension dùng phiên Courses đang có. Thông tin đăng nhập Moodle ở lại trong trình duyệt.'}</p>
          </div>
          <ol>{steps.map(([title, detail]) => <li key={title}><div><strong>{title}</strong><p>{detail}</p></div></li>)}</ol>
        </section>}
        {panel === 'faq' && <section className="faq public-panel">
          <h1>{en ? 'Before you start' : 'Trước khi bắt đầu'}</h1>
          <div className="faq-list">
            <details name="courseflow-faq"><summary>{en ? 'Which activities are supported?' : 'Pilot đọc được loại bài nào?'}</summary><p>{en ? 'The pilot supports individual Assignments. Quiz support is pending verification with sample quizzes on Courses.' : 'Pilot hỗ trợ Assignment cá nhân. Quiz đang chờ kiểm chứng trên Courses.'}</p></details>
            <details name="courseflow-faq"><summary>{en ? 'Does sync need an open Courses tab?' : 'Đồng bộ có cần giữ tab Courses mở không?'}</summary><p>{en ? 'Brave can sync from the background while the browser is running and your Courses session is active.' : 'Brave có thể đồng bộ nền khi trình duyệt đang chạy và phiên Courses còn hiệu lực.'}</p></details>
            <details name="courseflow-faq"><summary>{en ? 'What data is stored?' : 'CourseFlow lưu những dữ liệu nào?'}</summary><p>{en ? 'CourseFlow stores the fields needed to show and sync assignments.' : 'CourseFlow lưu các trường cần để hiển thị và đồng bộ bài tập.'} <Link href="/privacy">{en ? 'Privacy' : 'Quyền riêng tư'}</Link></p></details>
          </div>
        </section>}
      </main>
      <footer className="content-width landing-footer"><Link href="/privacy">{en ? 'Privacy' : 'Quyền riêng tư'}</Link><span>{en ? 'An independent HCMUS student project.' : 'Dự án độc lập cho sinh viên HCMUS.'}</span></footer>
    </div>
  );
}
