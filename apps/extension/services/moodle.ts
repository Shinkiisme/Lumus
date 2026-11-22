import { load } from 'cheerio/slim';
import { z } from 'zod';

export const coursesOrigin = 'https://courses.fit.hcmus.edu.vn';
const statusKeys = ['submissionstatus', 'submissionteam', 'extensionduedate', 'nosubmissionyet'] as const;
type Labels = Record<typeof statusKeys[number], string>;
const timelineModule = 'core_calendar_get_calendar_monthly_view';
const moduleId = /^[1-9][0-9]{0,14}$/;
const configSchema = z.object({
  sesskey: z.string().min(1).max(128),
  userId: z.coerce.number().int().positive(),
  language: z.string().regex(/^[a-z][a-z0-9_-]{0,15}$/i),
});

export const watchedAssignment = z.object({
  external_id: z.string().regex(/^assign:[1-9][0-9]{0,14}$/),
  course_id: z.number().int().positive(),
  course_name: z.string().min(1).max(500),
  title: z.string().min(1).max(500),
  due_at: z.string(),
});

type Assignment = z.infer<typeof watchedAssignment>;
type State = 'not_submitted' | 'draft' | 'reopened' | 'unknown';
type StateResult = { state: State | 'submitted'; extension: boolean; readable: boolean };

class SessionRequired extends Error {}
class ActivityUnavailable extends Error {}

function clean(value: unknown): string {
  return typeof value === 'string' ? value.normalize('NFC').replace(/\s+/g, ' ').trim() : '';
}

function canonicalActivityId(values: unknown[]) {
  for (const value of values) {
    if (typeof value !== 'string' || !value) continue;
    let url;
    try {
      url = new URL(value, coursesOrigin);
    } catch {
      continue;
    }
    if (url.origin !== coursesOrigin || url.pathname !== '/mod/assign/view.php') continue;
    const ids = url.searchParams.getAll('id');
    const [id] = ids;
    if (id && ids.length === 1 && moduleId.test(id)) return 'assign:' + id;
  }
  return null;
}

const calendarEvent = z.object({
  modulename: z.literal('assign'),
  eventtype: z.literal('due'),
  timestart: z.number().int().positive(),
  course: z.object({ id: z.number().int().positive(), fullname: z.string() }),
  name: z.string().optional(),
  activityname: z.string().optional(),
  viewurl: z.unknown().optional(),
  url: z.unknown().optional(),
  action: z.object({ url: z.unknown().optional() }).nullish(),
});

export function normalizeAssignment(value: unknown): Assignment | null {
  const parsed = calendarEvent.safeParse(value);
  if (!parsed.success) return null;
  const event = parsed.data;
  const id = canonicalActivityId([event.viewurl, event.url, event.action?.url]);
  const courseName = clean(event.course.fullname);
  const title = clean(event.activityname) || clean(event.name);
  const date = new Date(event.timestart * 1000);
  if (!id || !courseName || !title || !Number.isFinite(date.valueOf()) || date.getUTCFullYear() > 9999) return null;
  return {
    external_id: id,
    course_id: event.course.id,
    course_name: courseName.slice(0, 500),
    title: title.slice(0, 500),
    due_at: date.toISOString(),
  };
}

export function readAssignmentState(html: string, labels: Labels): StateResult {
  const $ = load(html);
  const summary = $('.submissionstatustable .submissionsummarytable').first();
  const rows = (summary.length ? summary : $('.submissionstatustable').first()).find('tr');
  const label = (row: (typeof rows)[number]) => clean($(row).children('th,td').first().text());
  const statusRows = rows.filter((_, row) => label(row) === labels.submissionstatus);
  const extension = rows.toArray().some((row) => label(row) === labels.extensionduedate);
  if (statusRows.length !== 1) return { state: 'unknown', extension, readable: false };
  if (rows.toArray().some((row) => label(row) === labels.submissionteam)) {
    return { state: 'unknown', extension, readable: true };
  }

  const cell = statusRows.first().children('th,td').eq(1);
  const classes = ['submitted', 'draft', 'reopened'] as const;
  const states = classes.filter((state) => cell.hasClass('submissionstatus' + state));
  const [state] = states;
  if (state && states.length === 1) return { state, extension, readable: true };
  if (states.length === 0 && clean(cell.text()) === labels.nosubmissionyet) {
    return { state: 'not_submitted', extension, readable: true };
  }
  return { state: 'unknown', extension, readable: false };
}

async function request(path: string, signal: AbortSignal, options: RequestInit = {}) {
  const response = await fetch(coursesOrigin + path, {
    credentials: 'include',
    redirect: 'manual',
    cache: 'no-store',
    ...options,
    signal: AbortSignal.any([signal, AbortSignal.timeout(8000)]),
  });
  if (response.type === 'opaqueredirect' || response.status === 401) throw new SessionRequired();
  if (path.startsWith('/mod/assign/view.php?') && [403, 404].includes(response.status)) throw new ActivityUnavailable();
  if (!response.ok) throw new Error('Unexpected Courses response');
  return response;
}

async function getConfig(signal: AbortSignal) {
  const html = await (await request('/my/', signal)).text();
  if (/<body\b[^>]+id=["']page-login-index["']/.test(html)) throw new SessionRequired();
  const config = /\bM\.cfg\s*=\s*(\{[^\r\n]+?\});/.exec(html)?.[1];
  if (!config) throw new Error('Dashboard config unavailable');
  return configSchema.parse(JSON.parse(config));
}

async function ajax(
  entries: Array<{ methodname: string; args: object }>,
  signal: AbortSignal,
  key?: string,
) {
  const info = [...new Set(entries.map((entry) => entry.methodname))].join(',');
  const params = new URLSearchParams({ info });
  if (key) params.set('sesskey', key);
  const response = await request('/lib/ajax/' + (key ? 'service.php?' : 'service-nologin.php?') + params, signal, {
    method: 'POST',
    credentials: key ? 'include' : 'omit',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(entries.map((entry, index) => ({ index, ...entry }))),
  });
  const values = z.array(z.object({
    error: z.boolean(), exception: z.object({ errorcode: z.string() }).optional(), data: z.unknown(),
  })).parse(await response.json());
  for (const entry of values) {
    if (entry.error && ['servicerequireslogin', 'invalidsesskey'].includes(entry.exception?.errorcode ?? '')) {
      throw new SessionRequired();
    }
  }
  if (values.length !== entries.length || values.some((entry) => entry.error)) throw new Error('AJAX response incomplete');
  return values.map((entry) => entry.data);
}

const monthlyCalendar = z.object({
  weeks: z.array(z.object({
    days: z.array(z.object({ events: z.array(z.unknown()).nullish() })),
  })),
});

function monthWindow(now: Date) {
  const parts = new Intl.DateTimeFormat('en', {
    timeZone: 'Asia/Ho_Chi_Minh', year: 'numeric', month: 'numeric',
  }).formatToParts(now);
  const year = Number(parts.find((part) => part.type === 'year')?.value);
  const month = Number(parts.find((part) => part.type === 'month')?.value);
  return [-1, 0, 1].map((offset) => {
    const target = new Date(Date.UTC(year, month - 1 + offset, 1));
    return { year: target.getUTCFullYear(), month: target.getUTCMonth() + 1, includenavigation: false };
  });
}

export type Collection = {
  status: 'connected' | 'scoped' | 'partial' | 'login_required' | 'failed';
  accountHash: string | null;
  active: Array<Assignment & { completion_state: State }>;
  completed: string[];
};

export async function collectAssignments(watch: string[], salt: string): Promise<Collection> {
  const signal = AbortSignal.timeout(100_000);
  const unavailable = { accountHash: null, active: [], completed: [] };
  try {
    const config = await getConfig(signal);
    const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(salt + ':' + config.userId));
    const accountHash = [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
    const keys = await ajax(statusKeys.map((stringid) => ({
      methodname: 'core_get_string',
      args: { stringid, component: 'assign', stringparams: [], lang: config.language },
    })), signal);
    const labels = Object.fromEntries(statusKeys.map((key, i) => [key, clean(keys[i])])) as Labels;
    if (Object.values(labels).some((text) => !text)) throw new Error('Status labels unavailable');

    const discovered = new Map<string, Assignment>();
    const conflicting = new Set<string>();
    let scopeLimited = false;
    let requestFailed = false;
    for (const args of monthWindow(new Date())) {
      try {
        const [response] = await ajax([{ methodname: timelineModule, args }], signal, config.sesskey);
        const result = monthlyCalendar.parse(response);
        for (const value of result.weeks.flatMap((week) => week.days.flatMap((day) => day.events ?? []))) {
          const event = value as { modulename?: string; eventtype?: string } | null;
          if (event?.modulename !== 'assign' || event.eventtype !== 'due') continue;
          const normalized = normalizeAssignment(value);
          if (!normalized) { scopeLimited = true; continue; }
          const previous = discovered.get(normalized.external_id);
          if (previous && (previous.due_at !== normalized.due_at || previous.course_id !== normalized.course_id)) {
            conflicting.add(normalized.external_id);
          }
          discovered.set(normalized.external_id, normalized);
        }
      } catch (error) {
        if (error instanceof SessionRequired) throw error;
        requestFailed = true;
      }
    }
    scopeLimited ||= conflicting.size > 0;

    const items = new Set(watch);
    for (const id of discovered.keys()) {
      if (!conflicting.has(id)) items.add(id);
    }
    const candidates = [...items].slice(0, 100);
    scopeLimited ||= items.size > candidates.length;
    const active: Collection['active'] = [];
    const completed: string[] = [];
    let next = 0;
    let nextRequestAt = Date.now();
    async function inspect() {
      while (next < candidates.length && !signal.aborted) {
        const id = candidates[next++];
        if (!id) break;
        try {
          const delay = Math.max(0, nextRequestAt - Date.now());
          nextRequestAt = Date.now() + delay + 250;
          if (delay) await new Promise((resolve) => setTimeout(resolve, delay));
          const identifier = id.slice('assign:'.length);
          const html = await (await request('/mod/assign/view.php?id=' + identifier, signal)).text();
          const result = readAssignmentState(html, labels);
          const candidate = discovered.get(id);
          if (result.state === 'submitted') {
            completed.push(id);
          } else if (candidate && !conflicting.has(id) && !result.extension) {
            active.push({ ...candidate, completion_state: result.state });
          }
          scopeLimited ||= !result.readable || result.extension;
        } catch (error) {
          if (error instanceof SessionRequired) throw error;
          if (error instanceof ActivityUnavailable) scopeLimited = true;
          else requestFailed = true;
        }
      }
    }
    // Three sequential queues bound the request fan-out for large course lists.
    await Promise.all([inspect(), inspect(), inspect()]);
    const finalConfig = await getConfig(signal);
    if (config.userId !== finalConfig.userId || config.sesskey !== finalConfig.sesskey) {
      return { ...unavailable, status: 'login_required' };
    }
    return {
      accountHash, active, completed: requestFailed ? [] : completed,
      status: requestFailed ? 'partial' : scopeLimited ? 'scoped' : 'connected',
    };
  } catch (error) {
    return { ...unavailable, status: error instanceof SessionRequired ? 'login_required' : 'failed' };
  }
}

// Returns the Microsoft sign-in URL from the public login page, or undefined if the markup changed.
export async function microsoftLoginUrl(signal: AbortSignal) {
  const html = await (await fetch(coursesOrigin + '/login/index.php', {
    credentials: 'include', cache: 'no-store', signal: AbortSignal.any([signal, AbortSignal.timeout(8000)]),
  })).text();
  const $ = load(html);
  const link = $('a.login-identityprovider-btn').filter((_, a) => /microsoft/i.test($(a).text())).attr('href');
  const url = link && new URL(link, coursesOrigin);
  return url && url.origin === coursesOrigin && url.pathname === '/auth/oauth2/login.php' ? url.href : undefined;
}
