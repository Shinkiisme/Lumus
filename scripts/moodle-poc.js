(async function collectCourseFlowSample({ includeDeadlines }) {
  const origin = 'https://courses.fit.hcmus.edu.vn';
  const timezone = 'Asia/Ho_Chi_Minh';
  const samplePerGroup = 4;
  if (location.origin !== origin || location.pathname !== '/my/') {
    return { status: 'open-authenticated-courses-dashboard' };
  }

  function loadModule(name) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(reject, 5000);
      window.require([name], (module) => {
        clearTimeout(timer);
        resolve(module);
      }, reject);
    });
  }

  function text(value) {
    return typeof value === 'string' ? value.normalize('NFC').replace(/\s+/g, ' ').trim() : '';
  }

  function activityUrl(event) {
    for (const value of [event.viewurl, event.url, event.action?.url]) {
      if (typeof value !== 'string' || !value) continue;
      let url;
      try {
        url = new URL(value, origin);
      } catch {
        continue;
      }
      if (url.origin !== origin || url.pathname !== '/mod/assign/view.php') continue;
      const ids = url.searchParams.getAll('id');
      if (ids.length === 1 && /^[1-9]\d*$/.test(ids[0])) {
        return { id: 'assign:' + ids[0], url: origin + '/mod/assign/view.php?id=' + ids[0] };
      }
    }
    return null;
  }

  function classify(fragment, labels) {
    const summary = fragment.querySelector('.submissionstatustable .submissionsummarytable')
      ?? fragment.querySelector('.submissionstatustable');
    if (!summary) return { completion_state: 'unknown', hasExtension: false };

    const rows = [...summary.querySelectorAll('tr')];
    const rowLabel = (row) => text(row.cells[0]?.textContent);
    const statusRows = rows.filter((row) => rowLabel(row) === labels.submissionstatus);
    const hasExtension = rows.some((row) => rowLabel(row) === labels.extensionduedate);
    const isTeam = rows.some((row) => rowLabel(row) === labels.submissionteam);
    if (statusRows.length !== 1 || isTeam) return { completion_state: 'unknown', hasExtension };

    const cell = statusRows[0].cells[1];
    const statuses = ['submitted', 'draft', 'reopened'].filter((status) =>
      cell?.classList.contains('submissionstatus' + status)
    );
    let completion_state = 'unknown';
    if (statuses.length === 1) completion_state = statuses[0];
    if (statuses.length === 0 && text(cell?.textContent) === labels.nosubmissionyet) {
      completion_state = 'not_submitted';
    }
    return { completion_state, hasExtension };
  }

  let ajax;
  let labels;
  try {
    ajax = await loadModule('core/ajax');
    const strings = await loadModule('core/str');
    const keys = ['submissionstatus', 'submissionteam', 'extensionduedate', 'nosubmissionyet'];
    const values = await strings.get_strings(keys.map((key) => ({ key, component: 'assign' })));
    labels = Object.fromEntries(keys.map((key, i) => [key, text(values[i])]));
    if (Object.values(labels).some((label) => !label)) return { status: 'missing-status-strings' };
  } catch {
    return { status: 'moodle-dependencies-unavailable' };
  }

  const syncedAt = new Date();
  const monthParts = new Intl.DateTimeFormat('en-CA', {
    timeZone: timezone, year: 'numeric', month: 'numeric',
  }).formatToParts(syncedAt);
  const year = Number(monthParts.find((part) => part.type === 'year').value);
  const month = Number(monthParts.find((part) => part.type === 'month').value);
  const previous = new Date(Date.UTC(year, month - 2, 1));
  const months = [[year, month], [previous.getUTCFullYear(), previous.getUTCMonth() + 1]];
  const candidates = new Map();
  const quizzes = new Set();
  let monthsRead = 0;
  let rejectedEvents = 0;
  for (const [y, m] of months) {
    let result;
    try {
      [result] = ajax.call([{
        methodname: 'core_calendar_get_calendar_monthly_view',
        args: { year: y, month: m, includenavigation: false },
      }], true, true, true, 8000);
      result = await result;
    } catch {
      continue;
    }
    if (!Array.isArray(result?.weeks)) continue;
    monthsRead++;
    const events = result.weeks.flatMap((week) => (week.days ?? []).flatMap((day) => day.events ?? []));
    for (const event of events) {
      if (!event || typeof event !== 'object') {
        rejectedEvents++;
        continue;
      }
      if (event.modulename === 'quiz' && event.eventtype === 'close' && Number.isSafeInteger(event.id)) {
        quizzes.add(event.id);
      }
      if (event.modulename !== 'assign' || event.eventtype !== 'due') continue;
      const activity = activityUrl(event);
      const courseId = event.course?.id;
      const courseName = text(event.course?.fullname);
      const title = text(event.activityname) || text(event.name);
      const timestamp = new Date(event.timestart * 1000);
      if (!activity || !Number.isSafeInteger(courseId) || courseId <= 0 || !courseName || !title ||
          !Number.isSafeInteger(event.timestart) || event.timestart <= 0 || !Number.isFinite(timestamp.valueOf())) {
        rejectedEvents++;
        continue;
      }

      const previousCandidate = candidates.get(activity.id);
      if (previousCandidate) {
        if (previousCandidate.courseId !== courseId || previousCandidate.due.valueOf() !== timestamp.valueOf()) {
          previousCandidate.hasConflict = true;
        }
        continue;
      }
      candidates.set(activity.id, {
        activity, courseId, courseName, title, due: timestamp, hasAction: Boolean(event.action),
      });
    }
  }

  const unique = [...candidates.values()];
  const usable = unique.filter((candidate) => !candidate.hasConflict);
  // shortcut: use a small read-only sample, expand coverage after verifying overrides and background authentication.
  const sample = [
    ...usable.filter((candidate) => candidate.hasAction).slice(0, samplePerGroup),
    ...usable.filter((candidate) => !candidate.hasAction).slice(0, samplePerGroup),
  ];
  const deadlines = [];
  let submitted = 0;
  let failedReads = 0;
  let unverifiedExtensions = 0;
  for (const candidate of sample) {
    let status;
    try {
      const response = await fetch(candidate.activity.url, {
        credentials: 'same-origin', redirect: 'manual', cache: 'no-store',
        signal: AbortSignal.timeout(8000),
      });
      if (!response.ok) throw new Error('activity response unavailable');
      const template = document.createElement('template');
      template.innerHTML = await response.text();
      status = classify(template.content, labels);
    } catch {
      failedReads++;
      continue;
    }
    if (status.completion_state === 'submitted') {
      submitted++;
      continue;
    }
    if (status.hasExtension) {
      unverifiedExtensions++;
      continue;
    }
    deadlines.push({
      external_id: candidate.activity.id,
      course_id: candidate.courseId,
      course_name: candidate.courseName,
      activity_type: 'assign',
      title: candidate.title,
      due_at: candidate.due.toISOString(),
      source_url: candidate.activity.url,
      completion_state: status.completion_state,
      last_synced_at: syncedAt.toISOString(),
    });
  }

  const report = {
    status: monthsRead === 0 ? 'calendar-unavailable' : 'partial-sample',
    source: 'courses-hcmus',
    scope: { monthCount: monthsRead, activityType: 'assign', complete: false },
    assignmentCandidates: unique.length,
    conflictingCandidates: unique.length - usable.length,
    rejectedEvents,
    quizCloseEvents: quizzes.size,
    sampledAssignments: sample.length,
    sampledCourses: new Set(sample.map((candidate) => candidate.courseId)).size,
    explicitlySubmittedAndFiltered: submitted,
    failedReads,
    unverifiedExtensions,
    pending: deadlines.filter((deadline) => deadline.completion_state !== 'unknown').length,
    unknown: deadlines.filter((deadline) => deadline.completion_state === 'unknown').length,
    overdue: deadlines.filter((deadline) => Date.parse(deadline.due_at) < syncedAt.valueOf()).length,
    normalizedRecords: deadlines.length,
  };
  if (includeDeadlines) report.deadlines = deadlines;
  return report;
})({ includeDeadlines: false });
