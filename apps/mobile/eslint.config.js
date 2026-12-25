import js from '@eslint/js';
import svelte from 'eslint-plugin-svelte';
import ts from 'typescript-eslint';

export default ts.config(
  { ignores: ['dist/', 'src-tauri/', 'src/lib/ipc/bindings.ts'] },
  js.configs.recommended,
  ...ts.configs.strict,
  ...svelte.configs.recommended,
  { files: ['**/*.svelte', '**/*.svelte.ts'], languageOptions: { parserOptions: { parser: ts.parser } } },
  {
    rules: {
      'no-undef': 'off',
      // Every call must go through the typed wrapper.
      'no-restricted-imports': ['error', { paths: [{ name: '@tauri-apps/api/core', message: 'Use lib/ipc.' }] }],
    },
  },
  { files: ['src/lib/ipc/index.ts'], rules: { 'no-restricted-imports': 'off' } },
);
