import { StrictMode, useEffect, useState, type FormEvent } from 'react';
import { createRoot } from 'react-dom/client';
import { browser } from 'wxt/browser';
import { webUrl } from '../../services/courseflow';
import './popup.css';

const states: Record<string, string> = {
  waiting: 'Đang chờ đồng bộ lần đầu', syncing: 'Đang đồng bộ',
  connected: 'Courses đã kết nối', partial: 'Lỗi khi đọc một phần dữ liệu',
  scoped: 'Một phần dữ liệu chưa được xác minh',
  login_required: 'Cần đăng nhập Courses', account_mismatch: 'Đang đăng nhập sai tài khoản Courses',
  failed: 'Đồng bộ gặp lỗi', busy: 'Vừa có lượt đồng bộ. Hãy thử lại sau một phút.',
};

type Snapshot = { configured: boolean; connected: boolean; state: { status: string; lastSuccess?: number } };

function Popup() {
  const [snapshot, setSnapshot] = useState<Snapshot>();
  const [code, setCode] = useState('');
  const [pending, setPending] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    let live = true;
    async function refresh() {
      try {
        const response = await browser.runtime.sendMessage({ type: 'state' });
        if (live && response?.ok) setSnapshot(response);
        else if (live) setError('Không đọc được trạng thái extension.');
      } catch {
        if (live) setError('Không kết nối được service worker.');
      }
    }
    void refresh();
    const timer = setInterval(refresh, 1300);
    return () => { live = false; clearInterval(timer); };
  }, []);

  async function act(type: 'pair' | 'sync' | 'disconnect') {
    setPending(true);
    setError('');
    try {
      const result = await browser.runtime.sendMessage({ type, ...(type === 'pair' ? { code } : {}) });
      if (!result?.ok) {
        setError(type === 'pair' ? 'Mã không hợp lệ, đã dùng hoặc đã hết hạn.' : 'Thao tác chưa thành công. Thử lại sau.');
      } else {
        setCode('');
      }
    } catch {
      setError('Không kết nối được service worker.');
    } finally {
      setPending(false);
    }
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void act('pair');
  }

  return (
    <main>
      <header><span className="mark" aria-hidden="true"><i /><i /><i /></span><h1>CourseFlow</h1></header>
      {!snapshot && <p>Đang tải trạng thái…</p>}
      {snapshot && !snapshot.configured && <p>Bản cài này cần địa chỉ Supabase và publishable key.</p>}
      {snapshot?.configured && (snapshot.connected ? <>
        <p className="connection" role="status">{states[snapshot.state.status] ?? 'Đang chờ đồng bộ'}</p>
        <p className="muted">{snapshot.state.lastSuccess
          ? 'Lần thành công gần nhất · ' + new Date(snapshot.state.lastSuccess).toLocaleString('vi-VN')
          : 'Chưa ghi nhận đồng bộ thành công'}</p>
        {snapshot.state.status === 'login_required' && <a href="https://courses.fit.hcmus.edu.vn/" target="_blank" rel="noreferrer">Đăng nhập Courses</a>}
        <button disabled={pending || snapshot.state.status === 'syncing'} onClick={() => void act('sync')}>Đồng bộ ngay</button>
        <button className="quiet" disabled={pending} onClick={() => void act('disconnect')}>Ngắt kết nối</button>
      </> : <form onSubmit={submit}>
        <label htmlFor="pair-code">Mã ghép nối từ CourseFlow</label>
        <input id="pair-code" value={code} onChange={(event) => setCode(event.target.value)}
          autoComplete="off" spellCheck={false} placeholder="Dán mã ghép nối" required />
        <button disabled={pending || code.trim().length !== 32}>Kết nối extension</button>
      </form>)}
      {error && <p role="alert" className="error">{error}</p>}
      <a className="web" href={webUrl} target="_blank" rel="noreferrer">Mở CourseFlow ↗</a>
    </main>
  );
}

createRoot(document.getElementById('root')!).render(<StrictMode><Popup /></StrictMode>);
