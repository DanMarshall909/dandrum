// Where the parts that a studio is served with lie. A studio holds none of them.
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const runtimeFolder = dirname(dirname(fileURLToPath(import.meta.url)));
export const dandrumFolder = dirname(dirname(runtimeFolder));
export const apiName = '@dandrum/studio';
export const apiFile = join(runtimeFolder, 'api/index.ts');
export const pageApiName = `${apiName}/page`;
export const pageApiFile = join(runtimeFolder, 'api/page.ts');
export const problemsFile = join(runtimeFolder, 'api/problems.ts');
export const packagesFolder = join(runtimeFolder, 'node_modules');
