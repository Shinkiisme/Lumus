import type { Metadata } from 'next';
import { cookies } from 'next/headers';
import type { ReactNode } from 'react';
import '@fontsource/be-vietnam-pro/400.css';
import '@fontsource/be-vietnam-pro/500.css';
import '@fontsource/be-vietnam-pro/600.css';
import '@fontsource/be-vietnam-pro/700.css';
import './globals.css';

export const metadata: Metadata = {
  title: 'CourseFlow · Hạn nộp từ Courses HCMUS',
  description: 'Theo dõi deadline chưa hoàn thành từ Courses HCMUS với đồng bộ tự động.',
  applicationName: 'CourseFlow',
  appleWebApp: { capable: true, statusBarStyle: 'default', title: 'CourseFlow' },
};

export default async function RootLayout({ children }: { children: ReactNode }) {
  const jar = await cookies();
  const lang = jar.get('cf-language')?.value === 'en' ? 'en' : 'vi';
  const savedTheme = jar.get('cf-theme')?.value;
  const theme = savedTheme === 'dark' || savedTheme === 'light' ? savedTheme : 'system';
  return <html lang={lang} data-theme={theme}><body>{children}</body></html>;
}
