import { browser } from 'wxt/browser';

export default defineContentScript({
  matches: [new URL(import.meta.env.WXT_COURSEFLOW_URL || 'http://localhost:3000').origin + '/*'],
  main() {
    void browser.runtime.sendMessage({ type: 'web' }).catch(() => undefined);
  },
});
