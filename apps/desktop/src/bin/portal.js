// Runs inside the official Portal page, with the session the user signed in with.
// Reads the timetable and the exam schedule of each asked term the Portal lists, and hands the raw
// tables to Lumus.
(() => {
  const ORIGIN = 'https://new-portal4.hcmus.edu.vn';
  const TERMS = __TERMS__;
  const signIn = path => /\/login\.aspx$/i.test(path);
  if (location.origin !== ORIGIN) return;
  if (signIn(location.pathname)) {
    window.ipc?.postMessage('show');
    window.__lumus = false;
    return;
  }
  if (window.__lumus) return;
  window.__lumus = true;

  const page = async (path, body) => {
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), 25000);
    try {
      const response = await fetch(ORIGIN + path, {
        method: body ? 'POST' : 'GET',
        body,
        credentials: 'include',
        cache: 'no-store',
        signal: ctrl.signal,
      });
      const url = new URL(response.url);
      if (url.origin !== ORIGIN || signIn(url.pathname)) throw 'login';
      if (!response.ok) throw 'network';
      // Signed in: the window steps aside while the tables are read.
      window.ipc.postMessage('hide');
      return new DOMParser().parseFromString(await response.text(), 'text/html');
    } catch (err) {
      throw err === 'login' ? 'login' : 'network';
    } finally {
      clearTimeout(timer);
    }
  };
  // Obout combo boxes keep their choices in a list, not in a <select>.
  const options = (doc, name) =>
    [...doc.querySelectorAll(`[id$="ob_Cbo${name}ItemsContainer"] ul.ob_iCboICBC li`)].map(
      (li, index) => ({
        text: li.querySelector('b')?.textContent.trim() ?? '',
        value: li.querySelector('i')?.textContent.trim() ?? '',
        index,
      }),
    );
  // Submit the page's own form for this term, as the browser would after choosing it.
  const query = async (path, button, years, terms, [year, semester]) => {
    const doc = await page(path);
    const submit = doc.querySelector(`[name$="$${button}"]`);
    if (!submit?.form) throw 'form';
    const prefix = submit.name.slice(0, submit.name.lastIndexOf('$') + 1);
    const data = new FormData(submit.form);
    data.set(submit.name, submit.value);
    for (const [name, want] of [[years, year], [terms, semester]]) {
      const option = options(doc, name).find(o => o.value === want);
      if (!option) throw 'term';
      const base = prefix + name;
      // Before the page's script runs, the value field carries its name twice.
      data.delete(`${base}$${base}`);
      data.set(base, option.value);
      data.set(`${base}$ob_Cbo${name}TB`, option.text);
      data.set(`${base}$ob_Cbo${name}SIS`, String(option.index));
    }
    return page(path, new URLSearchParams(data));
  };
  const table = (doc, id) => {
    const node = doc.getElementById(id);
    if (!node) return null;
    const text = cell => cell.textContent.replace(/\s+/g, ' ').trim();
    return {
      id,
      head: [...node.querySelectorAll('thead th')].map(text),
      rows: [...node.querySelectorAll('tbody tr')].map(tr => [...tr.cells].map(text)),
    };
  };

  (async () => {
    try {
      const found = [];
      for (const term of TERMS) {
        const pick = term.split('/');
        let classes, exams;
        try {
          const results = await Promise.allSettled([
            query('/SinhVien.aspx?pid=212', 'btnXem', 'cboNamHoc', 'cboHocKy', pick),
            query(
              '/SinhVien.aspx?pid=180',
              'btnXemLichThi',
              'cboNamHoc_gvDKHPLichThi',
              'cboHocKy_gvDKHPLichThi',
              pick,
            ),
          ]);
          // Both requests must finish before showing login again or starting the next term.
          const errors = results.filter(r => r.status === 'rejected').map(r => r.reason);
          if (errors.length) throw errors.includes('login') ? 'login' : errors.find(e => e !== 'term') ?? 'term';
          [classes, exams] = results.map(r => r.value);
        } catch (error) {
          // A term the Portal does not list yet is skipped; anything else stops the read.
          if (error === 'term') continue;
          throw error;
        }
        const tables = [
          table(classes, 'tbSVKQ'),
          table(classes, 'tbPDTKQ'),
          table(exams, 'tbLichThiGK'),
          table(exams, 'tbLichThiCK'),
        ].filter(Boolean);
        found.push({ term, tables });
      }
      if (!found.length) throw 'term';
      window.ipc.postMessage(JSON.stringify({ terms: found }));
    } catch (error) {
      // Still signing in: wait for the next page.
      if (error === 'login') {
        window.ipc.postMessage('show');
        window.__lumus = false;
        return;
      }
      window.ipc.postMessage(JSON.stringify({ error: String(error) }));
    }
  })();
})();
