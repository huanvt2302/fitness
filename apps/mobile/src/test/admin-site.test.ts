import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import { FIELD_ERRORS } from '../lib/ipc/bindings';

// The administration website, which the server delivers. Google, the sign-in service and the API are invented.
const FOLDER = '../../services/api/pages/admin';
const HTML = readFileSync(`${FOLDER}/index.html`, 'utf8');

type Answer = { status?: number; body?: unknown };
type Sent = { address: string; method: string; body: unknown; authorization: string | null };
type SignIn = { nonce: string; callback: (answer: { credential: string }) => void };

const use = { requests: 3, people: 1, inputTokens: 4000, outputTokens: 900 };
const saved = {
  hasSecret: true,
  isOn: true,
  provider: 'GOOGLE',
  address: '',
  model: 'model-a',
  keyEnd: '7890' as string | null,
  isKeyReadable: true,
  dailyLimit: 10,
  today: use,
  month: { ...use, requests: 1234 },
};
const problem = (status: number, field?: string, reason?: string): Answer => ({
  status,
  body: { title: '', status, code: 'X', fields: field ? [{ field, reason }] : [] },
});

let sent: Sent[];
let answers: Record<string, Answer>;
let google: SignIn | undefined;
let texts: Record<'vi' | 'en', Record<string, string>>;
const asked = (what: string) => sent.filter(({ method, address }) => `${method} ${address}` === what);
const button = (name: string) => screen.getByRole<HTMLButtonElement>('button', { name });
const field = (name: string) => screen.getByLabelText<HTMLInputElement>(name);
const enter = (name: string, value: string) => {
  field(name).value = value;
  field(name).dispatchEvent(
    new Event(field(name).tagName === 'SELECT' ? 'change' : 'input', { bubbles: true }),
  );
};

beforeEach(async () => {
  sent = [];
  google = undefined;
  answers = {
    'POST https://auth.test/token?grant_type=id_token': { body: { access_token: 'token-1' } },
    'POST https://auth.test/logout?scope=local': { status: 204 },
    'GET /api/v1/admin/ai': { body: saved },
  };
  vi.stubGlobal('fetch', (address: string, options: RequestInit) => {
    const method = options.method ?? 'GET';
    const authorization = new Headers(options.headers).get('authorization');
    const body: unknown = typeof options.body === 'string' ? JSON.parse(options.body) : null;
    sent.push({ address, method, body, authorization });
    const answer = answers[`${method} ${address}`];
    if (!answer) return Promise.reject(new TypeError('no connection'));
    const { status = 200, body: text = null } = answer;
    return Promise.resolve(new Response(status === 204 ? null : JSON.stringify(text), { status }));
  });
  vi.stubGlobal('google', {
    accounts: { id: { initialize: (options: SignIn) => (google = options), renderButton: vi.fn() } },
  });
  // `screen` keeps the body that was there first, so only its content changes.
  document.body.innerHTML = new DOMParser().parseFromString(HTML, 'text/html').body.innerHTML;
  Object.assign(document.body.dataset, { client: 'dev-client', auth: 'https://auth.test' });
  vi.resetModules();
  const file = resolve(FOLDER, 'app.js');
  ({ TEXTS: texts } = (await import(/* @vite-ignore */ file)) as { TEXTS: typeof texts });
  document.querySelector('script[src^="https://accounts.google.com"]')?.dispatchEvent(new Event('load'));
  await waitFor(() => expect(google).toBeDefined());
});

afterEach(() => {
  document.head.querySelectorAll('script').forEach((script) => script.remove());
  document.body.replaceChildren();
  vi.unstubAllGlobals();
});

async function signIn(now: Partial<typeof saved> = {}) {
  answers['GET /api/v1/admin/ai'] = { body: { ...saved, ...now } };
  google?.callback({ credential: 'from-google' });
  await waitFor(() => expect(button('Sign out')).toBeVisible());
}

test('both languages have the same words, also for every error of these routes', () => {
  expect(Object.keys(texts.vi).sort()).toEqual(Object.keys(texts.en).sort());
  const keys = [...HTML.matchAll(/data-t="([^"]+)"/g)].map(([, key]) => key ?? '');
  expect(keys.filter((key) => !(key in texts.en))).toEqual([]);
  const notHere = ['ai.off', 'ai.dayLimit', 'ai.serviceChanged'];
  const possible = FIELD_ERRORS.map(([name, reason]) => `${name}.${reason}`)
    .filter((key) => /^(ai|apiKey|address|dailyLimit|model)\./.test(key))
    .filter((key) => !notHere.includes(key));
  expect(possible.filter((key) => !(key in texts.en))).toEqual([]);
});

test('nothing but the sign-in shows before signing in, and the nonce is bound to the answer', async () => {
  expect(document.getElementById('admin')).not.toBeVisible();
  expect(sent).toEqual([]);
  const hash = google?.nonce;
  await signIn();
  const { body } = asked('POST https://auth.test/token?grant_type=id_token')[0] as {
    body: Record<string, string>;
  };
  expect(body).toMatchObject({ provider: 'google', id_token: 'from-google' });
  const bytes = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(body.nonce));
  expect(Buffer.from(bytes).toString('hex')).toBe(hash);
  expect(asked('GET /api/v1/admin/ai')[0]?.authorization).toBe('Bearer token-1');
  expect(document.getElementById('welcome')).not.toBeVisible();
  expect(screen.getByRole('row', { name: 'Requests 3 1,234' })).toBeVisible();
  expect(JSON.stringify([{ ...localStorage }, { ...sessionStorage }, document.cookie])).not.toContain(
    'token-1',
  );
});

test('who is not an administrator gets no further and is signed out', async () => {
  answers['GET /api/v1/admin/ai'] = problem(404);
  google?.callback({ credential: 'from-google' });
  expect(await screen.findByText('This account is not an administrator.')).toBeVisible();
  expect(document.getElementById('admin')).not.toBeVisible();
  expect(asked('POST https://auth.test/logout?scope=local')[0]?.authorization).toBe('Bearer token-1');
});

test('a refused sign-in has words and a new nonce', async () => {
  const first = google?.nonce;
  answers['POST https://auth.test/token?grant_type=id_token'] = { status: 400, body: { msg: 'no' } };
  google?.callback({ credential: 'from-google' });
  expect(await screen.findByText('Signing in did not work. Try again.')).toBeVisible();
  await waitFor(() => expect(google?.nonce).not.toBe(first));
});

test('a key is sent once, then forgotten by the page', async () => {
  await signIn({ keyEnd: null, model: '', isOn: false });
  expect(screen.getByText('The AI coach is off')).toBeVisible();
  expect(document.getElementById('test')).not.toBeVisible();
  enter('Service', 'ANTHROPIC');
  expect(screen.getByText(/platform\.claude\.com/)).toBeVisible();
  expect(field('Secret key')).toHaveAttribute('type', 'password');
  enter('Secret key', ' invented-key-4321 ');
  answers['POST /api/v1/admin/ai/models'] = { body: [{ id: 'model-b', name: 'Model <b>' }] };
  button('Load the models').click();
  await waitFor(() => expect(field('Model').tagName).toBe('SELECT'));
  expect(screen.getByRole('option', { name: 'Model <b> (model-b)' })).toBeInTheDocument();
  enter('Model', 'model-b');
  field('The AI coach is on for everyone').click();
  const now = { ...saved, provider: 'ANTHROPIC', model: 'model-b', keyEnd: '4321' };
  answers['PUT /api/v1/admin/ai'] = { body: now };
  button('Save').click();
  expect(await screen.findByText('Saved.')).toBeVisible();
  expect(asked('PUT /api/v1/admin/ai').map(({ body }) => body)).toEqual([
    {
      isOn: true,
      provider: 'ANTHROPIC',
      address: '',
      model: 'model-b',
      apiKey: 'invented-key-4321',
      dailyLimit: 10,
    },
  ]);
  expect(field('Secret key')).toHaveValue('');
  expect(screen.getByText(/^The saved key ends with 4321/)).toBeVisible();
  expect(screen.getByText('The AI coach is on')).toBeVisible();
  answers['POST /api/v1/admin/ai/test'] = { body: { ms: 1240 } };
  button('Test the saved settings').click();
  expect(await screen.findByText('The service answered in 1.2 s.')).toBeVisible();
});

test.each([
  [{ keyEnd: '' }, 'A key is saved. Leave this empty to keep it.', true],
  [{ keyEnd: null, isKeyReadable: false }, 'The saved key cannot be read any more. Enter it again.', false],
])('the state of the saved key has words (%o)', async (state, text, hasTest) => {
  await signIn(state);
  expect(screen.getByText(text)).toBeVisible();
  expect(screen.queryAllByRole('button', { name: 'Test the saved settings' })).toHaveLength(hasTest ? 1 : 0);
});

test('another service keeps neither key nor model, and only a compatible one has an address', async () => {
  await signIn();
  enter('Secret key', 'typed-for-google');
  enter('Service', 'COMPATIBLE');
  expect(field('Secret key')).toHaveValue('');
  expect(field('Model')).toHaveValue('');
  enter('Address', 'http://here');
  answers['PUT /api/v1/admin/ai'] = problem(422, 'address', 'format');
  button('Save').click();
  expect(await screen.findByText(/^Enter a public address/)).toBeVisible();
  expect(field('Address')).toHaveAttribute('aria-invalid', 'true');
  expect(field('Address')).toHaveFocus();
  enter('Service', 'GOOGLE');
  expect(field('Model')).toHaveValue('model-a');
  button('Save').click();
  await waitFor(() => expect(asked('PUT /api/v1/admin/ai')).toHaveLength(2));
  const bodies = asked('PUT /api/v1/admin/ai').map(({ body }) => body);
  expect(bodies).toMatchObject([{ address: 'http://here' }, { address: '', apiKey: null }]);
});

test('errors have words, and follow the language', async () => {
  await signIn();
  answers['POST /api/v1/admin/ai/models'] = problem(503, 'ai', 'keyRefused');
  button('Load the models').click();
  expect(await screen.findByText('The service refused the key. Check it.')).toBeVisible();
  button('Tiếng Việt').click();
  expect(screen.getByText('Dịch vụ từ chối khóa này. Hãy kiểm tra lại.')).toBeVisible();
  expect(document.documentElement.lang).toBe('vi');
  answers['POST /api/v1/admin/ai/test'] = problem(429);
  button('Thử cài đặt đã lưu').click();
  expect(await screen.findByText(/^Bạn thử quá nhiều lần/)).toBeVisible();
  delete answers['POST /api/v1/admin/ai/test'];
  button('Thử cài đặt đã lưu').click();
  expect(await screen.findByText(/^Không kết nối được/)).toBeVisible();
});

test('an ended session and signing out leave nothing behind', async () => {
  await signIn();
  enter('Secret key', 'typed-key');
  answers['PUT /api/v1/admin/ai'] = problem(401);
  button('Save').click();
  expect(await screen.findByText('You were signed out. Sign in again.')).toBeVisible();
  expect(document.getElementById('admin')).not.toBeVisible();
  expect(document.querySelector<HTMLInputElement>('#apiKey')?.value).toBe('');
  await signIn();
  button('Sign out').click();
  expect(document.getElementById('welcome')).toBeVisible();
  expect(asked('POST https://auth.test/logout?scope=local')).toHaveLength(2);
});

test('without the secret of the server there is nothing to enter', async () => {
  await signIn({ hasSecret: false, keyEnd: null });
  expect(screen.getByText(/^The server cannot store a key yet/)).toBeVisible();
  expect(document.getElementById('form')).not.toBeVisible();
});
