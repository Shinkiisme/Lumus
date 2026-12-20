// Runs only on the selected Courses site inside lumus-portal.
// Waits until the student finishes signing in with the matching Moodle account, then signals ready.
(() => {
  const ORIGIN = '__ORIGIN__';
  const EXPECTED = '__USERID__';
  if (location.origin !== ORIGIN) return;

  const isLogin = () => /\/login\//i.test(location.pathname);
  const currentUserId = () => {
    const attr = document.querySelector('[data-userid]')?.dataset?.userid;
    if (attr && /^\d+$/.test(attr) && attr !== '0' && attr !== '1') return attr;
    const links = document.querySelectorAll('a[href*="user/profile.php"]');
    for (const a of links) {
      const m = a.href.match(/[?&]id=(\d+)/);
      if (m && m[1] !== '0' && m[1] !== '1') return m[1];
    }
    return '';
  };

  let sent = false;
  const check = () => {
    if (sent) return;
    if (isLogin()) {
      window.ipc?.postMessage('show');
      return;
    }
    const uid = currentUserId();
    if (!uid) {
      window.ipc?.postMessage('show');
      return;
    }
    sent = true;
    if (uid === EXPECTED) {
      window.ipc?.postMessage('hide');
      window.ipc?.postMessage('ready');
    } else {
      window.ipc?.postMessage('wrong-account');
    }
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', check, { once: true });
  } else {
    check();
  }
})();
