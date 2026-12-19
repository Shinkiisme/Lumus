// Runs only on the student's CTĐA Portal. Keep credentials and registration IDs in the WebView.
(() => {
  const path = '/sinh-vien/ket-qua-dkhp';
  if (window !== top || location.origin !== 'https://portal.ctdb.hcmus.edu.vn' || window.__lumus) return;
  window.__lumus = true;
  async function read(action, data = '') {
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), 25000);
    try {
      const r = await fetch(path, {method: 'POST', signal: ctrl.signal, mode: 'same-origin',
        headers: {'X-Requested-With': 'XMLHttpRequest'}, body: new URLSearchParams({action, data})});
      const result = await r.json();
      if (!r.ok || result.Status !== 'OK' || !Array.isArray(result.Results)) throw Error();
      return result.Results;
    } finally { clearTimeout(timer); }
  }
  async function init() {
    if (/^\/login\/?$/i.test(location.pathname)) return;
    if (location.pathname.replace(/\/$/, '') !== path) {
      if ([...document.links].some(a => /logout|đăng xuất/i.test(a.textContent) || a.pathname === path)) location.replace(path);
      return;
    }
    const box = document.createElement('section');
    box.style.cssText = 'position:fixed;bottom:0;left:0;right:0;z-index:2147483647;background:white;color:#182738;padding:16px;font:18px/1.6 sans-serif;max-height:65vh;box-shadow:0 -2px 10px #0002;overflow:auto';
    box.innerHTML = `<b>Lumus · Nhập lịch học</b> <select aria-label="Học kỳ"></select>
      <details><summary>Nhập ngày nếu chưa có PDF đúng kỳ</summary>
      <label>Bắt đầu LT <input type="date"></label>
      <label>Bắt đầu TH <input type="date"></label>
      <label>Kết thúc <input type="date"></label></details>
      <button type="button" disabled>Lấy lịch</button> <span role="status">Đang tải học kỳ…</span>`;
    document.body.append(box);
    const select = box.querySelector('select'), button = box.querySelector('button'), status = box.querySelector('span');
    try {
      const terms = (await read('loadHocKy')).filter(t => Number.isInteger(t.MaHK));
      for (const t of terms) select.add(new Option(t.TenHK, t.MaHK));
      if (!terms.length) throw Error();
      select.selectedIndex = terms.findIndex(t => t.NamHoc.replace(/20(\d\d)/g, '$1') + '/' + t.ThuTuHK === '__CURRENT__');
      status.textContent = select.selectedIndex < 0 ? 'Chưa xác định được kỳ hiện tại. Hãy chọn học kỳ.' : 'Đã chọn kỳ theo lịch CTĐA. Bạn có thể đổi kỳ.';
      select.onchange = () => {
        for (const input of box.querySelectorAll('input')) input.value = '';
        status.textContent = 'Lịch kỳ khác được giữ lại.';
      };
      button.disabled = false;
      button.onclick = async () => {
        const term = terms[select.selectedIndex];
        if (!term) { status.textContent = "Hãy chọn học kỳ."; return; }
        button.disabled = select.disabled = true;
        status.textContent = 'Đang lấy lịch…';
        try {
          const rows = await read('loadKetQuaDKHP', JSON.stringify({MSSV:'', MaHK:term.MaHK}));
          const dates = [...box.querySelectorAll('input')].map(i => i.value);
          const courses = rows.map(({KyHieu,TenMH,MaLopHP,LichHocLT,LichHocTH,HocKy}) =>
            ({KyHieu,TenMH,MaLopHP,LichHocLT,LichHocTH,HocKy}));
          if (!courses.length) { status.textContent = 'Kỳ này chưa có môn đăng ký.'; return; }
          if (dates.some(Boolean) && courses.some(c => (c.LichHocLT && (!dates[0] || dates[0] > dates[2])) ||
              (c.LichHocTH && (!dates[1] || dates[1] > dates[2])))) {
            status.textContent = 'Kiểm tra ngày bắt đầu và kết thúc.';
            return;
          }
          window.ipc.postMessage(JSON.stringify({year:term.NamHoc, semester:term.ThuTuHK, courses, dates}));
        } catch { status.textContent = 'Chưa đọc được lịch. Thử đăng nhập lại.'; }
        finally { button.disabled = select.disabled = false; }
      };
    } catch { status.textContent = 'Chưa đọc được học kỳ. Hãy đăng nhập lại.'; }
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
