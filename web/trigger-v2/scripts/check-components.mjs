import fs from 'node:fs';
import path from 'node:path';

export function checkWorkspace(rootDir = process.cwd()) {
  const srcRoot = path.join(rootDir, 'src');
  const violations = [];
  const forbiddenBundle = '_ds_' + 'bundle';
  const forbiddenFixture = ['Felt', 'Kit'].join(' ');
  const forbiddenEngineImport = /from\s+['"][^'"]*engine\//;

  function walk(dir) {
    if (!fs.existsSync(dir)) return;
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const fullPath = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        walk(fullPath);
        continue;
      }
      if (!/\.(jsx?|tsx?|css|mjs)$/.test(entry.name)) continue;
      const content = fs.readFileSync(fullPath, 'utf8');
      const rel = path.relative(rootDir, fullPath).replaceAll(path.sep, '/');

      if (content.includes(forbiddenBundle)) {
        violations.push(`${rel}: forbidden bundle reference`);
      }
      if (content.includes(forbiddenFixture)) {
        violations.push(`${rel}: forbidden hard-coded fixture name`);
      }
      if (entry.name.endsWith('.jsx')) {
        const lineCount = content.split(/\r?\n/).length;
        if (lineCount >= 200) {
          violations.push(`${rel}: ${lineCount} lines exceeds 200-line component ceiling`);
        }
      }
      if (
        (rel.startsWith('src/components/') || rel.startsWith('src/primitives/')) &&
        forbiddenEngineImport.test(content)
      ) {
        violations.push(`${rel}: forbidden direct engine/ import in UI layer`);
      }
    }
  }

  walk(srcRoot);
  return violations;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const rootArg = process.argv[2] ? path.resolve(process.argv[2]) : process.cwd();
  const violations = checkWorkspace(rootArg);
  if (violations.length > 0) {
    for (const line of violations) {
      console.error(`check-components: ${line}`);
    }
    process.exit(1);
  }
  console.log('check-components: all architectural guardrails passed');
}
