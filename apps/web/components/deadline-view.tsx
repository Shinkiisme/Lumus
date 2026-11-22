'use client';

import Link from 'next/link';
import { useState } from 'react';
import { ArrowUpRight, CheckSquare, FileText, Search, Trash2 } from 'lucide-react';
import { dismissDeadlines } from '../app/actions';
import { countdown, dateKey, day, dayKey, formatTime, pushUrl, weekStart } from '../lib/dates';
import type { Deadline, Language } from '../lib/types';
import { PageControls, useViewportRows } from './viewport-list';

export function DeadlineView({ deadlines, locale, timezone, now, focused, lastSuccess, course, setCourse, loadError }: {
  deadlines: Deadline[]; locale: Language; timezone: string; now: number; focused: string;
  lastSuccess: number | null; course: string; setCourse: (course: string) => void; loadError: boolean;
}) {
  const t = (vi: string, en: string) => locale === 'en' ? en : vi;
  const [query, setQuery] = useState('');
  const [range, setRange] = useState('');
  const [page, setPage] = useState(0);
  const [selecting, setSelecting] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ text: string; error?: boolean }>();
  const rows = useViewportRows(56);

  const weekEnd = dateKey(weekStart(Date.parse(dayKey(now, timezone))) + 7 * day);
  const search = query.trim().toLocaleLowerCase(locale);
  const courseNames = new Map(deadlines.map((entry) => [entry.course_id, entry.course_name]));
  const entries = deadlines.filter((entry) => {
    const due = Date.parse(entry.due_at);
    return (!course || String(entry.course_id) === course)
      && (!focused || entry.external_id === focused)
      && (!search || entry.title.toLocaleLowerCase(locale).includes(search))
      && (range !== 'overdue' || due < now)
      && (range !== '24h' || (due >= now && due - now <= day))
      && (range !== 'week' || (due >= now && dayKey(due, timezone) < weekEnd));
  });
  const known = deadlines.filter((entry) => entry.completion_state !== 'unknown');
  const filters = [
    ['', t('Tất cả', 'All'), known.length],
    ['overdue', t('Quá hạn', 'Overdue'), known.filter((entry) => Date.parse(entry.due_at) < now).length],
    ['24h', t('24 giờ', '24 hours'), known.filter((entry) => { const delta = Date.parse(entry.due_at) - now; return delta >= 0 && delta <= day; }).length],
    ['week', t('Tuần này', 'This week'), known.filter((entry) => { const due = Date.parse(entry.due_at); return due >= now && dayKey(due, timezone) < weekEnd; }).length],
  ] as const;
  const counted = lastSuccess !== null || deadlines.length > 0;
  const pages = Math.max(1, Math.ceil(entries.length / rows.size));
  const current = Math.min(page, pages - 1);
  const selectedIds = entries.map((entry) => entry.external_id).filter((id) => selected.has(id));

  function resetPage() {
    setPage(0);
    setSelected(new Set());
    setResult(undefined);
  }

  function toggle(id: string) {
    setSelected((previous) => {
      const next = new Set(previous);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  async function removeSelected() {
    if (busy || selectedIds.length === 0 || !window.confirm(t(
      `Xóa ${selectedIds.length} hạn nộp khỏi CourseFlow? Chúng sẽ không xuất hiện lại khi đồng bộ.`,
      `Remove ${selectedIds.length} deadlines from CourseFlow? They will stay removed after syncing.`,
    ))) return;
    setBusy(true);
    setResult(undefined);
    try {
      const removed = await dismissDeadlines(selectedIds);
      if (removed === false) throw new Error('Dismissal failed');
      setSelected(new Set());
      setSelecting(false);
      setResult({ text: removed ? t(`Đã xóa ${removed} hạn nộp.`, `Removed ${removed} deadlines.`) :
        t('Các hạn nộp đã chọn đã rời khỏi danh sách.', 'The selected deadlines are no longer listed.') });
    } catch {
      setResult({ error: true, text: t('Chưa xóa được. Hãy thử lại.', 'Unable to remove these deadlines. Try again.') });
    } finally {
      setBusy(false);
    }
  }

  return <section className="deadline-view workspace-view" aria-label={t('Danh sách hạn nộp', 'Deadline list')}>
    <div className="deadline-toolbar" data-focused={Boolean(focused)}>
      {focused ? <Link href="/dashboard" className="text-link" onClick={(event) => pushUrl(event, '/dashboard')}>{t('Xem tất cả hạn nộp', 'Show all deadlines')}</Link> : <>
        <label className="search-field"><Search size={17} /><input aria-label={t('Tìm bài tập', 'Search assignments')}
          placeholder={t('Tìm bài tập', 'Search assignments')} value={query} disabled={busy}
          onChange={(event) => { setQuery(event.target.value); resetPage(); }} /></label>
        <select aria-label={t('Lọc theo môn', 'Filter by course')} value={course} disabled={busy}
          onChange={(event) => { setCourse(event.target.value); resetPage(); }}>
          <option value="">{t('Tất cả môn', 'All courses')}</option>
          {[...courseNames].map(([id, label]) => <option key={id} value={id}>{label}</option>)}
        </select>
      </>}
      <button className="button subtle" type="button" aria-pressed={selecting} disabled={busy || (!selecting && !entries.length)}
        onClick={() => { setSelecting(!selecting); setSelected(new Set()); setResult(undefined); }}>
        <CheckSquare size={16} />{selecting ? t('Bỏ chọn', 'Cancel') : t('Chọn', 'Select')}
      </button>
    </div>
    {!focused && <div className="deadline-filters" role="group" aria-label={t('Lọc thời gian', 'Filter by time')}>
      {filters.map(([value, label, count]) => <button key={value} type="button" aria-pressed={range === value} disabled={busy}
        data-alert={value === 'overdue' && count > 0} onClick={() => { setRange(value); resetPage(); }}>
        {label}<span>{counted ? count : '—'}</span>
      </button>)}
    </div>}
    {result && <p className="view-feedback" data-error={result.error} role={result.error ? 'alert' : 'status'}>{result.text}</p>}
    <div className="viewport-items deadline-list" ref={rows.ref}>
      {entries.length ? <ul>
        {entries.slice(current * rows.size, (current + 1) * rows.size).map((entry) => {
          const delta = Date.parse(entry.due_at) - now;
          const state = entry.completion_state === 'unknown' ? t('Chưa xác minh', 'Unverified') :
            entry.completion_state === 'draft' ? t('Bản nháp', 'Draft') :
              entry.completion_state === 'reopened' ? t('Cần nộp lại', 'Reopened') : '';
          return <li key={entry.external_id} data-color={entry.course_id % 6} data-selected={selected.has(entry.external_id)}>
            {selecting && <label className="row-select">
              <input type="checkbox" aria-label={t('Chọn ', 'Select ') + entry.title} checked={selected.has(entry.external_id)}
                disabled={busy} onChange={() => toggle(entry.external_id)} />
            </label>}
            <a href={entry.source_url} target="_blank" rel="noreferrer" title={entry.title}>
              <span className="course-dot" />
              <span className="assignment-title"><strong>{entry.title}</strong>
                <small>{entry.course_name}{state && <span className="state-chip">{state}</span>}</small></span>
              <span className="deadline-time" data-urgency={delta < 0 ? 'overdue' : delta <= day ? 'urgent' : delta <= 3 * day ? 'soon' : 'normal'}>
                <time dateTime={entry.due_at}>{formatTime(entry.due_at, locale, timezone)}</time>
                <small>{countdown(delta, locale)}</small>
              </span>
              <ArrowUpRight size={16} className="assignment-arrow" />
            </a>
          </li>;
        })}
      </ul> : <div className="empty">
        <FileText size={23} />
        <h2>{loadError ? t('Chưa xác định được danh sách', 'Unable to load the list') :
          focused ? t('Hạn nộp này không còn trong danh sách', 'This deadline is no longer listed') :
            lastSuccess === null && !deadlines.length ? t('Chờ lần đồng bộ đầu tiên', 'Waiting for the first sync') :
              deadlines.length ? t('Không có hạn nộp phù hợp', 'No matching deadlines') :
                t('Không còn hạn nộp', 'No deadlines remaining')}</h2>
      </div>}
    </div>
    <div className="view-footer">
      {selecting ? <button className="button danger" type="button" disabled={busy || !selectedIds.length}
        onClick={() => void removeSelected()} aria-label={t('Xóa hạn nộp đã chọn', 'Remove selected deadlines')}>
        <Trash2 size={15} />{busy ? t('Đang xóa…', 'Removing…') : t('Xóa ', 'Remove ') + selectedIds.length}
      </button> : <span className="muted">{entries.length} {t('hạn nộp', 'deadlines')}</span>}
      {pages > 1 && <PageControls page={current} pages={pages} onChange={setPage} locale={locale} />}
    </div>
  </section>;
}
