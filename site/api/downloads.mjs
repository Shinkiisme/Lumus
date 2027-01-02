// How many times an installer was downloaded, over all releases. Checksums and source bundles do not count.
const INSTALLER = /(\.apk|\.flatpak|-Setup\.exe|-macOS\.dmg|-Linux-x86_64\.tar\.gz)$/;

export const count = releases => releases.flatMap(r => r.assets)
  .filter(a => INSTALLER.test(a.name))
  .reduce((sum, a) => sum + a.download_count, 0);

export async function GET() {
  let total = 0;
  for (let page = 1, full = true; full; page++) {
    const reply = await fetch(`https://api.github.com/repos/Shinkiisme/Lumus/releases?per_page=100&page=${page}`, {
      headers: {"User-Agent": "Lumus-website"},
      signal: AbortSignal.timeout(8000),
    }).catch(() => null);
    if (!reply?.ok) return new Response(null, {status: 503});
    const releases = await reply.json();
    total += count(releases);
    full = releases.length === 100;
  }
  // GitHub allows few requests an hour, so the edge answers from its copy.
  return Response.json({total}, {headers: {"Cache-Control": "public, max-age=0, s-maxage=3600, stale-while-revalidate=604800"}});
}
