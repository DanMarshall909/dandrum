// A small studio in a folder of its own outside the repository, as a musician has one.
import { mkdtemp, mkdir, readdir, realpath, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

export const pageName = 'steps';
export const pageFile = `pages/${pageName}/main.tsx`;
export const scriptFile = 'script/main.ts';

export const pageSaying = text => `
import { createRoot } from 'react-dom/client';
import { useState } from 'react';
import { apiVersion } from '@dandrum/studio';

function Page() {
  const [word] = useState<string>('${text}');
  return <p>{word} on API {apiVersion}</p>;
}
createRoot(document.getElementById('root')!).render(<Page />);
`;

export const scriptPlaying = note => `
import { studio, type Span } from '@dandrum/studio';

export default studio({
  span: ({ from }: Span) => [{ track: 'bass', beat: from, note: ${note}, velocity: 1, length: 0.5 }],
});
`;

export async function makeStudio() {
  const folder = await realpath(await mkdtemp(join(tmpdir(), 'dandrum-studio-')));
  const save = async (name, text) => {
    await mkdir(dirname(join(folder, name)), { recursive: true });
    await writeFile(join(folder, name), text);
  };
  await save(pageFile, pageSaying('first'));
  await save(scriptFile, scriptPlaying(36));
  return {
    folder,
    save,
    files: async () => (await readdir(folder, { recursive: true })).sort(),
    remove: () => rm(folder, { recursive: true, force: true }),
  };
}
