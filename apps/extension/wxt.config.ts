import { defineConfig } from 'wxt';

export default defineConfig({
  modules: ['@wxt-dev/module-react'],
  manifest: () => {
    const apiUrl = process.env.WXT_SUPABASE_URL;
    const apiOrigin = apiUrl ? new URL(apiUrl).origin : null;
    return {
      name: 'CourseFlow',
      description: 'Đồng bộ hạn nộp Assignment từ Courses HCMUS vào CourseFlow.',
      icons: { 16: 'icon/16.png', 32: 'icon/32.png', 48: 'icon/48.png', 128: 'icon/128.png' },
      permissions: ['alarms', 'notifications', 'storage'],
      host_permissions: ['https://courses.fit.hcmus.edu.vn/*', ...(apiOrigin ? [apiOrigin + '/*'] : [])],
    };
  },
});
