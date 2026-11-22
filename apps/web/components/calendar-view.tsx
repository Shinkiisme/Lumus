'use client';

import { useState, type CSSProperties } from 'react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { dateKey, day, dayKey, weekStart } from '../lib/dates';
import type { Deadline, Language } from '../lib/types';
import { PageControls, useViewportRows } from './viewport-list';

export function CalendarView({ deadlines, locale, timezone, now, course, setCourse }: {
  deadlines: Deadline[]; locale: Language; timezone: string; now: number;
  course: string; setCourse: (course: string) => void;
}) {
  const t = (vi: string, en: string) => locale === 'en' ? en : vi;
  const currentDay = dayKey(now, timezone);
  const [anchor, setAnchor] = useState(currentDay);
  const [period, setPeriod] = useState<'month' | 'week'>('month');
  const [page, setPage] = useState(0);
  const rows = useViewportRows(48);
  const anchorDate = new Date(anchor);
  const year = anchorDate.getUTCFullYear();
  const month = anchorDate.getUTCMonth();
  const first = period === 'month' ? weekStart(Date.UTC(year, month, 1)) : weekStart(anchorDate.valueOf());
  const last = period === 'month' ? weekStart(Date.UTC(year, month + 1, 0)) + 6 * day : first + 6 * day;
  const dates = Array.from({ length: (last - first) / day + 1 }, (_, index) => first + day * index);
  const monthFormat = new Intl.DateTimeFormat(locale, { timeZone: 'UTC', month: 'long', year: 'numeric' });
  const dayFormat = new Intl.DateTimeFormat(locale, { timeZone: 'UTC', day: 'numeric', month: 'short' });
  const clockFormat = new Intl.DateTimeFormat(locale, { timeZone: timezone, hour: '2-digit', minute: '2-digit' });
  const weekdayFormat = new Intl.DateTimeFormat(locale, { timeZone: 'UTC', weekday: 'short' });
  const byDate = new Map<string, Deadline[]>();
  const courseNames = new Map(deadlines.map((entry) => [entry.course_id, entry.course_name]));
  for (const deadline of deadlines) {
    if (course && String(deadline.course_id) !== course) continue;
    const key = dayKey(new Date(deadline.due_at), timezone);
    const entries = byDate.get(key) ?? [];
    entries.push(deadline);
    byDate.set(key, entries);
  }

  const agenda = byDate.get(anchor) ?? [];
  const pages = Math.max(1, Math.ceil(agenda.length / rows.size));
  const current = Math.min(page, pages - 1);

  function selectDay(date: string) { setAnchor(date); setPage(0); }

  function move(amount: number) {
    selectDay(dateKey(period === 'month' ? Date.UTC(year, month + amount, 1) : anchorDate.valueOf() + 7 * day * amount));
  }

  return <section className="calendar workspace-view" aria-label={t('Lịch hạn nộp', 'Deadline calendar')}>
    <div className="calendar-bar">
      <h2 aria-live="polite">{period === 'month' ? monthFormat.format(anchorDate) : dayFormat.formatRange(first, last)}</h2>
      <select className="calendar-course" aria-label={t('Lọc theo môn', 'Filter by course')} value={course}
        onChange={(event) => { setCourse(event.target.value); setPage(0); }}>
        <option value="">{t('Tất cả môn', 'All courses')}</option>
        {[...courseNames].map(([id, label]) => <option key={id} value={id}>{label}</option>)}
      </select>
      <div className="calendar-controls">
        <button aria-label={t('Khoảng trước', 'Previous period')} className="button icon-button" onClick={() => move(-1)}><ChevronLeft size={19} /></button>
        <button className="button subtle" onClick={() => selectDay(currentDay)}>{t('Hôm nay', 'Today')}</button>
        <button aria-label={t('Khoảng sau', 'Next period')} className="button icon-button" onClick={() => move(1)}><ChevronRight size={19} /></button>
        <label className="sr-only" htmlFor="calendar-period">{t('Chế độ lịch', 'Calendar view')}</label>
        <select id="calendar-period" value={period} onChange={(event) => setPeriod(event.target.value === 'week' ? 'week' : 'month')}>
          <option value="month">{t('Tháng', 'Month')}</option><option value="week">{t('Tuần', 'Week')}</option>
        </select>
      </div>
    </div>
    <div className="calendar-content">
    <div className="calendar-grid" style={{ '--calendar-weeks': dates.length / 7 } as CSSProperties}>
      {dates.slice(0, 7).map((value) => <span key={value} className="weekday">{weekdayFormat.format(value)}</span>)}
      {dates.map((value) => {
        const key = dateKey(value);
        const events = byDate.get(key) ?? [];
        return <button key={key} type="button" className="day-cell" data-outside={new Date(value).getUTCMonth() !== month}
          data-today={key === currentDay} aria-pressed={key === anchor}
          aria-label={dayFormat.format(value) + ' · ' + events.length + t(' hạn nộp', ' deadlines')} onClick={() => selectDay(key)}>
          <span className="day-cell-top">
            <span className="day-number">{new Date(value).getUTCDate()}</span>
            {events.length > 0 && <span className="calendar-count" data-color={events[0].course_id % 6}>{events.length}</span>}
          </span>
          {events.length > 0 && <span className="calendar-dots" aria-hidden="true">
            {events.slice(0, 3).map((event) => <i key={event.external_id} data-color={event.course_id % 6} />)}
          </span>}
        </button>;
      })}
    </div>
    <div className="calendar-agenda">
      <div className="calendar-agenda-head">
        <h3>{dayFormat.format(anchorDate)}</h3>
        {agenda.length > 0 && <span className="agenda-badge">{agenda.length}</span>}
      </div>
      <div className="viewport-items" ref={rows.ref}>
        {agenda.slice(current * rows.size, (current + 1) * rows.size).map((entry) =>
          <a key={entry.external_id} data-color={entry.course_id % 6} href={entry.source_url} target="_blank" rel="noreferrer" title={entry.title}>
            <span className="course-dot" /><span className="assignment-title"><strong>{entry.title}</strong><small>{entry.course_name}</small></span>
            <time dateTime={entry.due_at}>{clockFormat.format(new Date(entry.due_at))}</time>
          </a>)}
        {!agenda.length && <p>{t('Không có hạn nộp trong ngày này.', 'No deadlines for this date.')}</p>}
      </div>
      {pages > 1 && <PageControls page={current} pages={pages} onChange={setPage} locale={locale} />}
    </div>
    </div>
  </section>;
}
