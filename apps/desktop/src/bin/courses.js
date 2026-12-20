// Runs only on the selected Courses site inside lumus-portal.
// Waits until the student finishes signing in with the matching Moodle account, then signals ready.
(() => {
  if (window !== window.top) return;
  const ORIGIN = '__ORIGIN__';
  const EXPECTED = '__USERID__';
  if (location.origin !== ORIGIN) return;

  const isLogin = () => /\/login\//i.test(location.pathname);
  const validUid = (raw) => {
    const s = String(raw ?? '');
    return /^\d+$/.test(s) && s !== '0' && s !== '1' ? s : '';
  };

  let sent = false;
  let probing = false;

  const handleUid = (uid) => {
    if (sent) return;
    if (!uid) {
      window.ipc?.postMessage('show');
      return;
    }
    if (uid === EXPECTED) {
      sent = true;
      window.ipc?.postMessage('hide');
      window.ipc?.postMessage('ready');
    } else {
      window.ipc?.postMessage('wrong-account');
    }
  };

  const check = () => {
    if (sent || probing) return;
    if (isLogin()) {
      window.ipc?.postMessage('show');
      return;
    }
    const cfg = window.M && window.M.cfg;
    if (!cfg || typeof cfg.sesskey !== 'string' || cfg.sesskey.length === 0) {
      window.ipc?.postMessage('show');
      return;
    }
    if (cfg.userId !== undefined && cfg.userId !== null) {
      handleUid(validUid(cfg.userId));
      return;
    }
    probing = true;
    const url =
      ORIGIN +
      '/lib/ajax/service.php?sesskey=' +
      encodeURIComponent(cfg.sesskey) +
      '&info=core_session_time_remaining';
    fetch(url, {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify([
        { index: 0, methodname: 'core_session_time_remaining', args: {} },
      ]),
    })
      .then((r) => (r.ok ? r.json() : null))
      .then((data) => {
        const entry = Array.isArray(data) ? data[0] : null;
        const uid =
          entry && entry.error === false ? validUid(entry.data?.userid) : '';
        handleUid(uid);
      })
      .catch(() => {
        window.ipc?.postMessage('show');
      })
      .finally(() => {
        probing = false;
      });
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', check, { once: true });
    window.addEventListener('load', check, { once: true });
  } else {
    check();
    if (document.readyState !== 'complete') {
      window.addEventListener('load', check, { once: true });
    }
  }
})();
