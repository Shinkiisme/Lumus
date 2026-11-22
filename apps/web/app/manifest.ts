import type { MetadataRoute } from 'next';

export default function manifest(): MetadataRoute.Manifest {
  return {
    name: 'CourseFlow', short_name: 'CourseFlow', lang: 'vi',
    description: 'Theo dõi hạn nộp từ Courses HCMUS.',
    start_url: '/dashboard', scope: '/', display: 'standalone',
    theme_color: '#202125', background_color: '#f7f7f5',
    icons: [
      { src: '/icons/192', sizes: '192x192', type: 'image/png' },
      { src: '/icons/512', sizes: '512x512', type: 'image/png', purpose: 'any' },
    ],
  };
}
