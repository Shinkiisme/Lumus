const supabaseUrl = process.env.NEXT_PUBLIC_SUPABASE_URL;
const supabaseKey = process.env.NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY;

export const supabaseConfig = supabaseUrl && supabaseKey && /^sb_publishable_/.test(supabaseKey)
  ? { url: supabaseUrl, key: supabaseKey }
  : null;
export const siteUrl = (process.env.NEXT_PUBLIC_SITE_URL || 'http://localhost:3000').replace(/\/$/, '');
export const coursesUrl = 'https://courses.fit.hcmus.edu.vn/';
export const extensionUrl = process.env.NEXT_PUBLIC_EXTENSION_URL || '';
export const vapidPublicKey = process.env.NEXT_PUBLIC_VAPID_PUBLIC_KEY || '';
