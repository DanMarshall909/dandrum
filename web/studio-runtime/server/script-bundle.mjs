// Makes one runnable text of a studio's script and everything it imports, so that a version of it is whole.
import { join } from 'node:path';
import { build } from 'esbuild';
import { apiFile, apiName } from './runtime-paths.mjs';

/** The text, and the files of the studio it was made from. A mistake is an error of the form `file:line:column: what`. */
export async function bundleScript(folder, file) {
  try {
    const { outputFiles, metafile } = await build({
      absWorkingDir: folder,
      entryPoints: [join(folder, file)],
      alias: { [apiName]: apiFile },
      bundle: true,
      write: false,
      metafile: true,
      format: 'esm',
      platform: 'node',
      target: 'node20',
      sourcemap: 'inline',
      sourceRoot: `${folder}/`,
      logLevel: 'silent',
    });
    return { code: outputFiles[0].text, files: Object.keys(metafile.inputs).filter(input => !input.startsWith('..')) };
  } catch (error) {
    if (!error.errors?.length) throw error;
    throw new Error(error.errors.map(({ text, location }) =>
      location ? `${location.file}:${location.line}:${location.column + 1}: ${text}` : text).join('\n'));
  }
}
