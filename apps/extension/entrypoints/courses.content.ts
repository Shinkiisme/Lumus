import { browser } from 'wxt/browser';

export default defineContentScript({
  matches: ['https://courses.fit.hcmus.edu.vn/*'],
  main() {
    if (!location.pathname.startsWith('/login/') && document.querySelector('.usermenu')) {
      void browser.runtime.sendMessage({ type: 'visit' }).catch(() => undefined);
    }
  },
});
