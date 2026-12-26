import { waitFor } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';

import type { DataCounts, DataOverview, ExportReady, ImportPreview, Problem } from '../../lib/ipc';
import { placeOf } from '../../lib/problems';
import { router } from '../../lib/router.svelte';
import { answer, button, closeApp, fail, goBack, later, open, page, tab, tap, title } from '../../test/app';

afterEach(async () => {
  vi.unstubAllGlobals();
  await closeApp();
});

const none: DataCounts = {
  activities: 0,
  routes: 0,
  sets: 0,
  routines: 0,
  exercises: 0,
  plans: 0,
  goals: 0,
  habits: 0,
  stepDays: 0,
};
const overview = (counts: Partial<DataCounts> = {}): DataOverview => ({
  counts: { ...none, ...counts },
  imported: 0,
  firstDate: counts.activities ? '2027-01-04' : null,
  databaseBytes: 1,
  lastExportAtMs: null,
});
const prepared = (changes: Partial<ExportReady> = {}): ExportReady => ({
  counts: { ...none, activities: 12, sets: 40 },
  social: 'LEFT_OUT',
  posts: 0,
  bytes: 2_340_000,
  openLeftOut: false,
  leftOut: 0,
  ...changes,
});
const preview = (changes: Partial<ImportPreview> = {}): ImportPreview => ({
  createdAtMs: 1_700_000_000_000,
  appVersion: '0.5.0',
  sameAccount: true,
  inFile: { ...none, activities: 12 },
  toAdd: { ...none, activities: 2 },
  ...changes,
});
const problem: Problem = { atMs: 0, appVersion: '0.5.0', source: 'ANDROID', place: 'RecordingService.kt:1' };

type Handlers = Parameters<typeof open>[1];
async function openData(handlers: Handlers = {}) {
  const app = await open('SIGNED_IN', { data_overview: () => overview({ activities: 12 }), ...handlers });
  await tab('Profile');
  await tap('Settings');
  await title('Settings');
  await tap(/^Your data/);
  await title('Your data');
  return app;
}
async function openPart(name: string, handlers: Handlers) {
  const app = await openData(handlers);
  await tap(name);
  await title(name);
  return app;
}

test('the overview says what is where, and warns when nothing was ever saved', async () => {
  await openData();
  expect(await page().findByText(/12 workouts · 0 sets · since Jan 4, 2027/)).toBeInTheDocument();
  expect(page().getByText(/never saved a file/)).toBeInTheDocument();
  expect(page().getByRole('heading', { name: 'On the FitnessCircle server' })).toBeInTheDocument();
});

test('without records there is nothing to delete, but a file can still be saved', async () => {
  await openData({ data_overview: () => overview() });
  expect(await page().findByText('No fitness records yet')).toBeInTheDocument();
  expect(await button('Save a file')).toBeInTheDocument();
  expect(page().queryByRole('button', { name: /Delete all/ })).toBeNull();
});

test('deleting asks first, offers to save a file, and then shows what is left', async () => {
  let now = overview({ activities: 12 });
  const app = await openData({
    data_overview: () => now,
    data_delete_local: () => (now = overview()),
  });
  await tap(/Delete all fitness records/);
  await answer('Save a file');
  await title('Save a file');
  expect(app.asked('data_delete_local')).toEqual([]);
  goBack();
  await title('Your data');
  await tap(/Delete all fitness records/);
  await answer('Delete everything');
  expect(await page().findByText('No fitness records yet')).toBeInTheDocument();
  expect(document.body).toHaveTextContent('All fitness records on this phone were deleted.');
  expect(app.asked('data_delete_local')).toHaveLength(1);
});

test('a file is prepared with what was chosen, and closing the dialog changes nothing', async () => {
  let place = false;
  const app = await openPart('Save a file', {
    data_export_prepare: () => prepared({ social: 'OFFLINE', openLeftOut: true, leftOut: 2 }),
    data_export_save: () => place,
  });
  const social = page().getByRole('checkbox', { name: /Also my profile/ });
  expect(social).not.toBeChecked();
  social.click();
  await tap('Prepare the file');
  expect(await page().findByText('The file is ready. It takes at most 2.3 MB.')).toBeInTheDocument();
  expect(app.asked('data_export_prepare')).toEqual([{ withSocial: true }]);
  expect(page().getByText(/because there is no internet/)).toBeInTheDocument();
  expect(page().getByText(/still open is not in the file/)).toBeInTheDocument();
  expect(page().getByText(/^2 records have values/)).toBeInTheDocument();
  await tap('Choose where to save');
  await waitFor(() => expect(app.asked('data_export_save')).toHaveLength(1));
  expect(page().queryByRole('alert')).toBeNull();
  place = true;
  await tap('Choose where to save');
  expect(await page().findByText('Saved.')).toBeInTheDocument();
  expect(page().getByText(/Copy it to a computer/)).toBeInTheDocument();
});

test('after a full place the file still waits, after a lost file it is made again', async () => {
  let reason = 'full';
  await openPart('Save a file', {
    data_export_prepare: () => prepared(),
    data_export_save: () => fail('STORAGE', ['transfer', reason]),
  });
  await tap('Prepare the file');
  await tap('Choose where to save');
  expect(await page().findByRole('alert')).toHaveTextContent('There is not enough space');
  reason = 'gone';
  await tap('Choose where to save');
  await waitFor(() => expect(page().getByRole('alert')).toHaveTextContent('The prepared file is gone'));
  expect(await button('Prepare the file')).toBeInTheDocument();
});

test('preparing can be cancelled, and its late answer is not shown', async () => {
  const file = later<ExportReady>();
  const app = await openPart('Save a file', { data_export_prepare: () => file.answer });
  await tap('Prepare the file');
  expect(await page().findByText(/Keep the app open/)).toBeInTheDocument();
  await tap('Cancel');
  await waitFor(() => expect(app.asked('data_transfer_cancel')).toHaveLength(1));
  file.arrive(prepared());
  expect(await button('Prepare the file')).toBeInTheDocument();
  await waitFor(() =>
    expect(page().getByRole('button', { name: 'Prepare the file' })).not.toHaveAttribute('aria-disabled'),
  );
  expect(page().queryByText(/The file is ready/)).toBeNull();
  expect(page().queryByRole('alert')).toBeNull();
});

test('leaving the screen gives up the prepared file', async () => {
  const app = await openPart('Save a file', { data_export_prepare: () => prepared() });
  await tap('Prepare the file');
  await page().findByText(/The file is ready/);
  goBack();
  await title('Your data');
  expect(app.asked('data_transfer_cancel')).toHaveLength(1);
});

test('a file is looked at first, then added', async () => {
  const app = await openPart('Restore from a file', {
    data_import_open: () => preview({ sameAccount: false }),
    data_import_apply: () => ({ ...none, activities: 2, plans: 1 }),
  });
  await tap('Choose a file');
  expect(await page().findByText(/This file comes from another account/)).toBeInTheDocument();
  expect(page().getByText(/deleted here after saving/)).toBeInTheDocument();
  expect(app.asked('data_import_apply')).toEqual([]);
  await tap('Add to this phone');
  expect(await page().findByText(/Added 2 workouts and 1 plans/)).toBeInTheDocument();
});

test('a file with nothing new cannot be added, and a damaged one says so', async () => {
  const app = await openPart('Restore from a file', { data_import_open: () => preview({ toAdd: none }) });
  await tap('Choose a file');
  expect(await page().findByText(/already on this phone/)).toBeInTheDocument();
  expect(page().queryByRole('button', { name: 'Add to this phone' })).toBeNull();
  app.replace({ data_import_open: () => fail('VALIDATION', ['file', 'damaged']) });
  await tap('Choose a file');
  expect(await page().findByRole('alert')).toHaveTextContent('Nothing was added');
});

test('the person is told once that the app stopped, also before signing in', async () => {
  const app = await open('SIGNED_OUT', { problem_list: () => [problem] });
  app.tell('APP_STOPPED');
  await waitFor(() =>
    expect(document.body).toHaveTextContent('FitnessCircle stopped unexpectedly last time.'),
  );
  document.querySelectorAll('button').forEach((b) => b.textContent?.trim() === 'Show' && b.click());
  await title('Problems');
  expect(await page().findByText('RecordingService.kt:1')).toBeInTheDocument();
  expect(page().getByText(/Nothing is sent/)).toBeInTheDocument();
});

test('the list of problems can be copied, selected and deleted', async () => {
  let list = [problem];
  const app = await open('SIGNED_OUT', {
    problem_list: () => list,
    problem_clear: () => {
      list = [];
      return null;
    },
  });
  await tap('Problems');
  await title('Problems');
  const writeText = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal('navigator', { languages: ['en'], clipboard: { writeText } });
  await tap('Copy');
  expect(await page().findByText('Copied.')).toBeInTheDocument();
  writeText.mockRejectedValue(new Error('refused'));
  await tap('Copy');
  expect(await page().findByText(/The text is selected/)).toBeInTheDocument();
  expect(getSelection()?.toString()).toContain('RecordingService.kt:1');
  await tap('Delete the list');
  expect(await page().findByText('No problems written down.')).toBeInTheDocument();
  expect(app.asked('problem_clear')).toHaveLength(1);
});

test('a screen that fails is replaced, written down without its words, and can be left', async () => {
  const broken = { ...overview(), counts: null } as unknown as DataOverview;
  const app = await open('SIGNED_IN', { data_overview: () => broken });
  await router.push({ name: 'data' });
  expect(await page().findByText('This screen could not be shown.')).toBeInTheDocument();
  await waitFor(() => expect(app.asked('problem_report')).toHaveLength(1));
  expect(JSON.stringify(app.asked('problem_report'))).not.toMatch(/null|undefined|Cannot/);
  await tap('Go to start');
  await waitFor(() => expect(router.stack).toHaveLength(1));
});

test('the place of an error never holds its message', () => {
  const error = new Error('typed: secret.js:1:2');
  error.stack =
    'Error: typed: secret.js:1:2\n    at run (http://tauri.localhost/assets/index-Ab_1.js:10:345)';
  expect(placeOf(error)).toBe('index-Ab_1.js:10:345');
  expect(placeOf('typed words')).toBe('unknown');
});

test('the privacy policy opens in the browser only when this build has one', async () => {
  const app = await open('SIGNED_IN', {
    phone_page_open: () => fail('CAPABILITY_UNAVAILABLE', ['policy', 'noBrowser']),
  });
  await tab('Profile');
  await tap('Settings');
  await tap(/^Account/);
  await title('Account');
  await tap(/Privacy policy/);
  expect(await page().findByText('This phone has no browser.')).toBeInTheDocument();
  expect(app.asked('phone_page_open')).toEqual([{ page: 'POLICY' }]);
  await closeApp();
  await open('SIGNED_IN', {
    app_status: () => ({ appVersion: '1', schemaVersion: 7, hasPolicy: false, session: 'SIGNED_IN' }),
  });
  await tab('Profile');
  await tap('Settings');
  await tap(/^Account/);
  await title('Account');
  expect(page().queryByRole('button', { name: /Privacy policy/ })).toBeNull();
});
