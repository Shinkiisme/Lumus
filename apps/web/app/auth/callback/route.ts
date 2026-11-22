import { NextResponse, type NextRequest } from 'next/server';
import { siteUrl } from '../../../lib/config';
import { serverSupabase } from '../../../lib/supabase';

export async function GET(request: NextRequest) {
  const code = request.nextUrl.searchParams.get('code');
  const supabase = await serverSupabase();
  if (code && supabase) {
    const { error } = await supabase.auth.exchangeCodeForSession(code);
    if (!error) return NextResponse.redirect(siteUrl + '/dashboard');
  }
  return NextResponse.redirect(siteUrl + '/?auth=error');
}
