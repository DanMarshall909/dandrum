// Serves a studio's pages from their TypeScript sources. React, Vite and the studio API come from
// this package, so that a studio needs no package.json, no node_modules and no build.
import { existsSync } from 'node:fs';
import { createServer as createHttpServer } from 'node:http';
import { join } from 'node:path';
import react from '@vitejs/plugin-react';
import { createServer as createViteServer } from 'vite';
import { apiFile, apiName, pageApiFile, pageApiName, problemsFile, runtimeFolder } from './runtime-paths.mjs';

/** The only address a studio is served on: this computer's own. */
export const host = '127.0.0.1';
export const pageFileOf = name => `pages/${name}/main.tsx`;
const pagePath = /^\/pages\/([^/?]+)\/(?:\?.*)?$/;

// Nothing in it can end the script it stands in.
const inScript = value => JSON.stringify(value).replaceAll('<', '\\u003c');

const pageHtml = (name, source, shown) => `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>${name}</title>
  </head>
  <body>
    <div id="root"></div>
    <script>globalThis.dandrumStudio = ${inScript(shown)};</script>
    <script type="module" src="/@fs${encodeURI(problemsFile)}"></script>
    <script type="module" src="/@fs${encodeURI(source)}"></script>
  </body>
</html>
`;

const noRequests = async () => ({ error: { message: 'There is no script to answer.' } });

/**
 * Starts serving the studio in `folder`. What Vite keeps between runs goes to `cacheDir`, outside the studio.
 * `request(name, value)` answers a page with `{ result }` or `{ error }`, and `ask(name, args)` is told what it asks.
 */
export async function startStudioServer({ folder, cacheDir, port = 0, request = noRequests, ask = () => {} }) {
  let shown = { script: null, host: null, problem: null };
  const http = createHttpServer();
  const vite = await createViteServer({
    configFile: false,
    envFile: false,
    // Packages are found from the root, so the root is this package and not the studio.
    root: runtimeFolder,
    cacheDir,
    appType: 'custom',
    logLevel: 'silent', // a mistake is given to whoever asked for the file
    // The packages in the cache are ready to run.
    plugins: [react({ exclude: [/\/node_modules\//, `${cacheDir}/**`] })],
    resolve: { alias: [{ find: pageApiName, replacement: pageApiFile }, { find: apiName, replacement: apiFile }], dedupe: ['react', 'react-dom'] },
    // Named so that Vite does not find them on the first page, and then load that page a second time.
    optimizeDeps: { noDiscovery: true, include: ['react', 'react-dom/client', 'react/jsx-runtime', 'react/jsx-dev-runtime'] },
    server: { middlewareMode: true, hmr: { server: http, overlay: false }, fs: { strict: true, allow: [folder, runtimeFolder, cacheDir] } },
  });

  // Vite's own connection to each page, which it gives to this computer's pages alone.
  vite.ws.on('studio:hello', (_, page) => page.send('studio:shown', shown));
  vite.ws.on('studio:ask', ({ name, args }) => ask(name, args));
  vite.ws.on('studio:request', async ({ id, name, value }, page) => page.send('studio:answer', { id, ...(await request(name, value)) }));

  const answerPage = async (request, response, next) => {
    const name = pagePath.exec(request.url ?? '')?.[1];
    if (name === undefined) return next();
    if (request.headers.host !== `${host}:${http.address().port}`) {
      // A site elsewhere that had its name lead here could read the page otherwise.
      response.writeHead(403, { 'Content-Type': 'text/plain; charset=utf-8' });
      return response.end('A studio is served only under its own address.');
    }
    const file = pageFileOf(decodeURIComponent(name));
    const source = join(folder, file);
    if (!existsSync(source)) {
      response.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      return response.end(`This studio has no ${file}.`);
    }
    const html = await vite.transformIndexHtml(request.url, pageHtml(name, source, shown));
    response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
    return response.end(html);
  };
  http.on('request', (request, response) =>
    answerPage(request, response, () => vite.middlewares(request, response)).catch(error => {
      response.writeHead(500, { 'Content-Type': 'text/plain; charset=utf-8' });
      response.end(String(error?.message ?? error));
    }));
  await new Promise((resolve, reject) => http.once('error', reject).listen(port, host, resolve));

  const pages = `http://${host}:${http.address().port}/pages/`;
  return {
    pages,
    pageUrl: name => `${pages}${encodeURIComponent(name)}/`,
    /** Shows every open page what has changed of `script`, `host` or `problem`, and later pages all of it. */
    show(changed) {
      shown = { ...shown, ...changed };
      vite.ws.send('studio:shown', changed);
    },
    /** What is wrong with a saved file of a page, or nothing. */
    async mistakeIn(file) {
      const source = join(folder, file);
      vite.moduleGraph.onFileChange(source);
      try {
        await vite.transformRequest(`/@fs${source}`);
        return undefined;
      } catch (error) {
        const at = error.loc ? `:${error.loc.line}:${error.loc.column + 1}` : '';
        return `${file}${at}: ${error.message.split('\n')[0].replaceAll(`${folder}/`, '')}`;
      }
    },
    async close() {
      await vite.close();
      http.closeAllConnections();
      await new Promise(resolve => http.close(resolve));
    },
  };
}
