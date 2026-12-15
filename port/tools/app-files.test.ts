import { expect, test } from 'bun:test';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { displayVersion } from './app-files.ts';

test('release number precedes an optional channel suffix', () => {
	expect(displayVersion({ version: '1.150.0', release: 1 })).toBe('1.150.0.1');
	expect(displayVersion({ version: '1.150.0-insider', release: 1 })).toBe('1.150.0.1-insider');
});

test('English packaging keeps default messages and language tools', () => {
	const app = mkdtempSync(join(tmpdir(), 'rscode-english-'));
	try {
		const keep = ['product.json', 'extensions/json/package.nls.json', 'extensions/json/bundle.l10n.json',
			'extensions/json/package.nls.en.json', 'node_modules/typescript/lib/tsserver.js'];
		const remove = ['extensions/vscode-language-pack-de/package.json', 'extensions/language-pack-fr/package.json',
			'extensions/json/package.nls.de.json', 'extensions/json/bundle.l10n.fr.json',
			'node_modules/typescript/lib/ja/diagnosticMessages.generated.json'];
		for (const name of [...keep, ...remove]) {
			mkdirSync(dirname(join(app, name)), { recursive: true });
			writeFileSync(join(app, name), '{}');
		}
		const run = () => Bun.spawnSync([join(import.meta.dir, 'linux/english-only'), app]).exitCode;
		expect(run()).toBe(0);
		expect(run()).toBe(0);
		for (const name of keep) expect(existsSync(join(app, name))).toBe(true);
		for (const name of remove) expect(existsSync(join(app, name))).toBe(false);
	} finally {
		rmSync(app, { recursive: true, force: true });
	}
});
