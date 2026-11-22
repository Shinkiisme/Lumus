import { ImageResponse } from 'next/og';

export async function GET(_: Request, { params }: { params: Promise<{ size: string }> }) {
  const { size } = await params;
  if (size !== '192' && size !== '512') return new Response(null, { status: 404 });
  const width = Number(size);
  return new ImageResponse(<div style={{
    width, height: width, background: '#ff6a3f', display: 'flex', alignItems: 'center', justifyContent: 'center', gap: width * .055,
  }}>
    {[.22, .35, .48].map((height) => <div key={height} style={{
      width: width * .105, height: width * height, borderRadius: width * .034,
      background: '#1b1c20', alignSelf: 'center',
    }} />)}
  </div>, { width, height: width, headers: { 'Cache-Control': 'public, max-age=86400' } });
}
