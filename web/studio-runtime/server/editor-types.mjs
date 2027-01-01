// Lets an editor find the types of the studio API and of React for a studio, which has no packages of its own.
import { writeFile } from 'node:fs/promises';
import { join, relative } from 'node:path';
import ts from 'typescript';
import { apiFile, apiName, packagesFolder, pageApiFile, pageApiName } from './runtime-paths.mjs';

/** The settings file an editor reads. It names where Dandrum is on this computer, so a studio's git leaves it out. */
export const editorSettingsFile = 'tsconfig.json';

const settings = {
  compilerOptions: {
    target: 'ES2022',
    module: 'ESNext',
    moduleResolution: 'Bundler',
    lib: ['ES2022', 'DOM', 'DOM.Iterable'],
    jsx: 'react-jsx',
    strict: true,
    noEmit: true,
    skipLibCheck: true,
    allowImportingTsExtensions: true,
    types: [],
    paths: {
      [apiName]: [apiFile],
      [pageApiName]: [pageApiFile],
      react: [join(packagesFolder, '@types/react')],
      'react/*': [join(packagesFolder, '@types/react/*')],
      'react-dom/*': [join(packagesFolder, '@types/react-dom/*')],
    },
  },
  include: ['script', 'pages', 'starter'],
};

export async function writeEditorSettings(folder) {
  await writeFile(join(folder, editorSettingsFile), `${JSON.stringify(settings, null, 2)}\n`);
}

/** What an editor would underline in a studio's files, each as `file:line: message`. */
export function typeErrors(folder) {
  const read = ts.readConfigFile(join(folder, editorSettingsFile), ts.sys.readFile);
  const { options, fileNames } = ts.parseJsonConfigFileContent(read.config, ts.sys, folder);
  return ts.getPreEmitDiagnostics(ts.createProgram(fileNames, options)).map(({ file, start, messageText }) => {
    const message = ts.flattenDiagnosticMessageText(messageText, ' ');
    if (!file) return message;
    return `${relative(folder, file.fileName)}:${file.getLineAndCharacterOfPosition(start).line + 1}: ${message}`;
  });
}
