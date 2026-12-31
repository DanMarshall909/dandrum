// Records what a page's built files were made from, and checks that record against the sources present.
//
// A page's built files (dist/) are checked in, so that a build of Dandrum needs no Node.js. That leaves room for
// a source to change without a build. The Vite plugin here writes dist/.source-hash on every build: the page's
// own source files and one hash of their contents. `--check` computes the hash again and names a page whose
// sources are not the ones its built files were made from. Hashes, not file times: Git does not keep times.
//
//   vite.config.mjs:  plugins: [..., sourceHashPlugin()]
//   node scripts/page-source-hash.mjs --check <page folder>...
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const OUT_FOLDER = 'dist';
export const HASH_FILE = '.source-hash';
/** Sources of every page that has them, whether or not a module imports them. */
export const ALWAYS_SOURCES = ['index.html', 'package.json', 'package-lock.json', 'vite.config.mjs', 'tsconfig.json'];
const PACKAGES = 'node_modules';

const posix = file => file.split(path.sep).join('/');

const hashOf = bytes => createHash('sha256').update(bytes).digest('hex');

/**
 * The record of a page built from `sources`, which are paths from the page's folder: the hash of each, so that a
 * changed one can be named, and one hash of them all.
 */
export function recordOf(page, sources) {
  const each = Object.fromEntries([...new Set(sources)].sort().map(source => [source, hashOf(readFileSync(path.join(page, source)))]));
  return { hash: hashOf(JSON.stringify(each)), sources: each };
}

/** The files of the page's own that a build read: its modules, less the packages it installs, and its fixed files. */
function sourcesOf(page, moduleIds) {
  const modules = [...moduleIds]
    .filter(id => !id.startsWith('\0'))
    .map(id => id.split('?')[0])
    .filter(file => path.isAbsolute(file) && !file.split(path.sep).includes(PACKAGES) && existsSync(file))
    .map(file => posix(path.relative(page, file)));
  return [...modules, ...ALWAYS_SOURCES.filter(file => existsSync(path.join(page, file)))];
}

/** A Vite plugin that writes the record beside the built files. */
export function sourceHashPlugin() {
  let page;
  let configured = [];
  return {
    name: 'dandrum-source-hash',
    apply: 'build',
    configResolved(config) {
      page = config.root;
      // What the build configuration itself imports, such as a banner or this file, changes what is built too.
      configured = config.configFileDependencies ?? [];
    },
    generateBundle() {
      const record = recordOf(page, sourcesOf(page, [...this.getModuleIds(), ...configured]));
      this.emitFile({ type: 'asset', fileName: HASH_FILE, source: `${JSON.stringify(record, null, 2)}\n` });
    },
  };
}

/** What is wrong with a page's built files, or null when they were made from the sources present. */
export function staleness(page) {
  const recordFile = path.join(page, OUT_FOLDER, HASH_FILE);
  if (!existsSync(recordFile)) return `its built files have no ${OUT_FOLDER}/${HASH_FILE}, so they cannot be checked`;
  let record;
  try {
    record = JSON.parse(readFileSync(recordFile, 'utf8'));
    if (typeof record.hash !== 'string' || typeof record.sources !== 'object' || record.sources === null) throw new Error('not a record');
  } catch {
    return 'its built files have a record that cannot be read';
  }
  const sources = Object.keys(record.sources);
  const missing = sources.find(source => !existsSync(path.join(page, source)));
  if (missing) return `its built files are stale: ${missing} is missing`;
  const added = ALWAYS_SOURCES.find(file => existsSync(path.join(page, file)) && !sources.includes(file));
  if (added) return `its built files are stale: ${added} was added since they were built`;
  const now = recordOf(page, sources);
  const changed = sources.find(source => now.sources[source] !== record.sources[source]);
  if (changed) return `its built files are stale: ${changed} has changed since they were built`;
  return now.hash === record.hash ? null : 'its built files have a record that was changed by hand';
}

function main(argv) {
  const pages = argv.filter(argument => argument !== '--check');
  if (!argv.includes('--check') || pages.length === 0) {
    console.error('usage: node scripts/page-source-hash.mjs --check <page folder>...');
    return 2;
  }
  let stale = 0;
  for (const page of pages) {
    const problem = staleness(page);
    if (problem === null) continue;
    stale += 1;
    console.error(`${page}: ${problem}. Run: npm ci --prefix ${page} && npm run build --prefix ${page}`);
  }
  if (stale === 0) console.log(`${pages.length} page${pages.length === 1 ? '' : 's'}: built files are current.`);
  return stale === 0 ? 0 : 1;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) process.exit(main(process.argv.slice(2)));
