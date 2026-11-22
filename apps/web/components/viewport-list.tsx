'use client';

import { useEffect, useRef, useState } from 'react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import type { Language } from '../lib/types';

export function useViewportRows(rowHeight: number) {
  const ref = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState(1);

  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    // Rows can be shorter on small screens via CSS, so prefer the rendered row height.
    const measure = () => setSize(Math.max(1, Math.floor(element.clientHeight /
      (element.querySelector('li, a')?.getBoundingClientRect().height || rowHeight))));
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    measure();
    return () => observer.disconnect();
  }, [rowHeight]);

  return { ref, size };
}

export function PageControls({ page, pages, onChange, locale }: {
  page: number; pages: number; onChange: (page: number) => void; locale: Language;
}) {
  const english = locale === 'en';
  return <div className="page-controls" aria-label={english ? 'Pagination' : 'Phân trang'}>
    <span aria-live="polite">{english ? 'Page ' : 'Trang '}{page + 1} / {pages}</span>
    <button className="button icon-button" type="button" aria-label={english ? 'Previous page' : 'Trang trước'}
      disabled={page === 0} onClick={() => onChange(page - 1)}><ChevronLeft size={17} /></button>
    <button className="button icon-button" type="button" aria-label={english ? 'Next page' : 'Trang sau'}
      disabled={page + 1 >= pages} onClick={() => onChange(page + 1)}><ChevronRight size={17} /></button>
  </div>;
}
