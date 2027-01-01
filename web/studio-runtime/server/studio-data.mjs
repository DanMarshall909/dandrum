// The data files of a studio as its script reads and writes them: YAML, each replaced as a whole.
import { existsSync, mkdirSync, readFileSync, realpathSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve, sep } from 'node:path';
import { Document, isScalar, isSeq, parseDocument, visit } from 'yaml';

const extension = '.yaml';
/** What begins the name of the instrument's own data. Any other name is the open song's. */
const instrumentFolder = 'data/';
const songsFolder = 'songs/';

export const isDataFile = file => file.endsWith(extension) && (file.startsWith(instrumentFolder) || file.startsWith(songsFolder));

/** Puts `text` in the place of a file, which holds what it held until all of it is written. */
export function replaceFile(file, text, write = writeFileSync) {
  mkdirSync(dirname(file), { recursive: true });
  const part = join(dirname(file), `.${basename(file)}.part`);
  try {
    write(part, text);
    renameSync(part, file);
  } catch (error) {
    rmSync(part, { force: true });
    throw error;
  }
}

function toText(value) {
  const document = new Document(value);
  // A row of steps is easier to read, and to compare, on one line.
  visit(document, { Seq(_, row) { if (row.items.every(isScalar)) row.flow = true; } });
  return document.toString({ lineWidth: 0, flowCollectionPadding: false });
}

function toValue(text, file) {
  const document = parseDocument(text);
  const [mistake] = document.errors;
  if (mistake) {
    const [{ line, col }] = mistake.linePos;
    throw new Error(`${file}:${line}:${col}: ${mistake.message.split(/ at line |\n/)[0]}`);
  }
  return document.toJS() ?? undefined;
}

/** `song` is the open one. With `isRender` nothing is written to disk, and the script still reads what it wrote. */
export function openData({ folder, song, isRender }) {
  const written = new Map(); // by file, the text that the script wrote last
  const isWithin = (inner, outer) => inner.startsWith(outer + sep);

  function fileOf(name) {
    const isInstruments = String(name).startsWith(instrumentFolder);
    const place = isInstruments ? instrumentFolder : `${songsFolder}${song}/`;
    const file = `${place}${isInstruments ? name.slice(instrumentFolder.length) : name}${extension}`;
    const path = resolve(folder, file);
    let existing = path; // a link may lead elsewhere
    while (!existsSync(existing)) existing = dirname(existing);
    const real = realpathSync(existing);
    const top = realpathSync(folder);
    if (!isWithin(path, resolve(folder, place)) || (real !== top && !isWithin(real, top)))
      throw new Error(`The data "${name}" would be ${path}, which is not in the studio's ${place} folder.`);
    return file;
  }
  function textOf(file) {
    if (isRender && written.has(file)) return written.get(file);
    try {
      return readFileSync(join(folder, file), 'utf8');
    } catch (error) {
      if (error.code === 'ENOENT') return undefined;
      throw error;
    }
  }

  return {
    read(name) {
      const file = fileOf(name);
      const text = textOf(file);
      return text === undefined ? undefined : toValue(text, file);
    },
    write(name, value) {
      const file = fileOf(name);
      const text = toText(value);
      if (!isRender) replaceFile(join(folder, file), text);
      written.set(file, text);
    },
    openSong(name) {
      song = name;
    },
    /** What a saved file holds, as `{ name, data }`, or nothing if the script wrote it or it is of another song. */
    changed(file) {
      const place = [instrumentFolder, `${songsFolder}${song}/`].find(start => file.startsWith(start));
      const text = place && textOf(file);
      if (!place || (text !== undefined && text === written.get(file))) return undefined;
      written.delete(file);
      const name = (place === instrumentFolder ? file : file.slice(place.length)).slice(0, -extension.length);
      return { name, data: text === undefined ? undefined : toValue(text, file) };
    },
  };
}
