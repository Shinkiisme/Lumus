const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const test = require('node:test');
const { runInNewContext } = require('node:vm');

const origin = 'https://courses.fit.hcmus.edu.vn';
const program = readFileSync(new URL('moodle-poc.js', 'file://' + __filename), 'utf8');
const deadlineProgram = program.replace('includeDeadlines: false', 'includeDeadlines: true');
const labels = ['Submission status', 'Group', 'Extension due date', 'Nothing submitted'];

test('exits on a different origin or a logged-out Moodle page', async () => {
  for (const location of [
    { origin: 'https://example.org', pathname: '/my/' },
    { origin, pathname: '/login/index.php' },
  ]) {
    const result = await runInNewContext(program, { location });
    assert.equal(result.status, 'open-authenticated-courses-dashboard');
  }
});

test('filters explicit submissions, retains unknown states, and leaves failures partial', async () => {
  const date = 1795324800;
  const baseEvent = {
    modulename: 'assign', eventtype: 'due', timestart: date,
    course: { id: 7, fullname: 'Sample course' }, activityname: 'Assignment',
  };
  const events = Array.from({ length: 6 }, (_, index) => ({
    ...baseEvent, url: origin + '/mod/assign/view.php?id=' + (index + 1) + '&action=editsubmission',
    action: index < 4 ? {} : undefined,
  }));
  events.push({ ...events[5], timestart: date + 3600 });
  events.push({ ...baseEvent, url: 'https://example.org/mod/assign/view.php?id=8' });

  const mockRows = new Map([
    ['1', [['Submission status', 'Submitted', 'submissionstatussubmitted']]],
    ['2', [['Submission status', 'Draft', 'submissionstatusdraft']]],
    ['3', [['Grading status', 'Graded', 'submissiongraded']]],
    ['5', [['Submission status', 'Submitted', 'submissionstatussubmitted'], ['Group', 'Team']]],
  ]);
  let activeRows;
  let calendarCalls = 0;
  const sandbox = {
    location: { origin, pathname: '/my/' }, URL, AbortSignal, setTimeout, clearTimeout,
    window: {
      require([name], resolve) {
        if (name === 'core/str') return resolve({ get_strings: async () => labels });
        resolve({
          call: () => [Promise.resolve({
            weeks: [{ days: [{ events: calendarCalls++ === 0 ? events : [] }] }],
          })],
        });
      },
    },
    fetch: async (url) => {
      assert.equal(new URL(url).origin, origin);
      assert.equal(new URL(url).searchParams.has('action'), false);
      const id = new URL(url).searchParams.get('id');
      if (id === '4') throw new Error('offline');
      activeRows = mockRows.get(id);
      return { ok: true, text: async () => '' };
    },
    document: {
      createElement() {
        const rows = activeRows.map(([label, value, className]) => ({
          cells: [{ textContent: label }, { textContent: value, classList: { contains: (name) => name === className } }],
        }));
        return { content: { querySelector: () => ({ querySelectorAll: () => rows }) } };
      },
    },
  };
  const result = await runInNewContext(deadlineProgram, sandbox);
  assert.equal(result.scope.complete, false);
  assert.equal(result.conflictingCandidates, 1);
  assert.equal(result.rejectedEvents, 1);
  assert.equal(result.explicitlySubmittedAndFiltered, 1);
  assert.equal(result.failedReads, 1);
  assert.equal(result.pending, 1);
  assert.equal(result.unknown, 2);
  assert.equal(result.deadlines[0].external_id, 'assign:2');
  assert.equal(Date.parse(result.deadlines[0].due_at), date * 1000);
  assert.equal(result.deadlines[0].source_url, origin + '/mod/assign/view.php?id=2');
});
