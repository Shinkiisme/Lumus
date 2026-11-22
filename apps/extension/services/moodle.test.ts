import { describe, expect, it } from 'vitest';
import { normalizeAssignment, readAssignmentState } from './moodle';

const labels = {
  submissionstatus: 'Submission status', submissionteam: 'Group', extensionduedate: 'Extension',
  nosubmissionyet: 'No submission yet',
};

describe('Moodle Assignment evidence', () => {
  const content = (rows: string) => '<div class="submissionstatustable"><table>' + rows + '</table></div>';
  const statusRow = (value: string, css = '') => '<tr><th>Submission status</th><td class="' + css + '">' + value + '</td></tr>';

  it('uses submission state and ignores grades', () => {
    expect(readAssignmentState(content(statusRow('Submitted', 'submissionstatussubmitted')), labels).state).toBe('submitted');
    expect(readAssignmentState(content(statusRow('Draft', 'submissionstatusdraft')), labels).state).toBe('draft');
    expect(readAssignmentState(content(statusRow('Reopened', 'submissionstatusreopened')), labels).state).toBe('reopened');
    expect(readAssignmentState(content(statusRow('No submission yet')), labels).state).toBe('not_submitted');
    expect(readAssignmentState(content('<tr><th>Grade</th><td>Graded</td></tr>'), labels).state).toBe('unknown');
  });

  it('keeps group submission and flags a personal extension', () => {
    const html = content('<tr><th>Group</th><td>HCMUS</td></tr>' +
      statusRow('Submitted', 'submissionstatussubmitted') + '<tr><th>Extension</th><td>Later</td></tr>');
    expect(readAssignmentState(html, labels)).toEqual({ state: 'unknown', extension: true, readable: true });
  });

  it('normalizes the same course module independently of the Calendar event ID', () => {
    const event = { modulename: 'assign', eventtype: 'due', timestart: 1795324800, name: 'Bài tập',
      course: { id: 77, fullname: 'Môn học' }, action: { url: '/mod/assign/view.php?id=428&action=editsubmission' } };
    expect(normalizeAssignment(event)).toMatchObject({ external_id: 'assign:428', course_id: 77 });
    expect(normalizeAssignment({ ...event, action: { url: 'https://example.net/mod/assign/view.php?id=428' } })).toBeNull();
    expect(normalizeAssignment({ ...event, action: { url: '/mod/assign/view.php?id=428&id=500' } })).toBeNull();
  });
});
