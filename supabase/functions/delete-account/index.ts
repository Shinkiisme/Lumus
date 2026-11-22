import { admin } from '../_shared/admin.ts';

Deno.serve(async (request) => {
  if (request.method !== 'POST') return new Response(null, { status: 405 });
  const token = /^Bearer (\S+)$/.exec(request.headers.get('authorization') ?? '')?.[1];
  if (!token) return new Response(null, { status: 401 });
  try {
    const client = admin();
    const { data: { user }, error } = await client.auth.getUser(token);
    if (error || !user) return new Response(null, { status: 401 });
    const result = await client.auth.admin.deleteUser(user.id);
    return new Response(null, { status: result.error ? 500 : 204 });
  } catch {
    return new Response(null, { status: 500 });
  }
});
