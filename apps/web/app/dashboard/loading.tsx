import { Brand } from '../../components/brand';

export default function Loading() {
  return <main className="content-width setup" aria-busy="true"><div className="setup-card"><Brand /><h1>Đang tải CourseFlow…</h1></div></main>;
}
