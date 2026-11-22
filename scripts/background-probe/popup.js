const button = document.querySelector('button');
const output = document.querySelector('[role="status"]');

button.addEventListener('click', async () => {
  button.disabled = true;
  output.textContent = 'Đang kiểm tra…';
  try {
    const result = await chrome.runtime.sendMessage({ type: 'check-background' });
    output.textContent = JSON.stringify(result, null, 2);
  } catch {
    output.textContent = 'Không đọc được kết quả từ service worker.';
  } finally {
    button.disabled = false;
  }
});
