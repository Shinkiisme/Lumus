import Link from 'next/link';

export function Brand() {
  return <Link href="/" className="brand" aria-label="CourseFlow">
    <span className="brand-mark" aria-hidden="true"><i /><i /><i /></span>
    <span>CourseFlow</span>
  </Link>;
}
