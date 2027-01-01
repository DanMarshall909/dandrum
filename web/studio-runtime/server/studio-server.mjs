// Serves a studio's pages and loads its script from their TypeScript sources. React, Vite and the studio API come from
// this package, so that a studio needs no package.json, no node_modules and no build.
import { existsSync } from 'node:fs';
import { createServer as createHttpServer } from 'node:http';
import { join } from 'node:path';
import react from '@vitejs/plugin-react';
import { createServer as createViteServer } from 'vite';
import { apiFile, apiName, runtimeFolder } from './runtime-paths.mjs';

/** The only address a studio is served on: this computer's own. */
export const host = '127.0.0.1';
export const pageFileOf = name => `pages/${name}/main.tsx`;
const pagePath = /^\/pages\/([^/?]+)\/(?:\?.*)?$/;

const pageHtml = (name, source) => `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>${name}</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/@fs${encodeURI(source)}"></script>
  </body>
</html>
`;

/** Starts serving the studio in `folder`. What Vite keeps between runs goes to `cacheDir`, outside the studio. */
export async function startStudioServer({ folder, cacheDir, port = 0 }) {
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
    resolve: { alias: { [apiName]: apiFile }, dedupe: ['react', 'react-dom'] },
    // Named so that Vite does not find them on the first page, and then load that page a second time.
    optimizeDeps: { noDiscovery: true, include: ['react', 'react-dom/client', 'react/jsx-runtime', 'react/jsx-dev-runtime'] },
    server: { middlewareMode: true, hmr: { server: http }, fs: { strict: true, allow: [folder, runtimeFolder, cacheDir] } },
  });

  const answerPage = async (request, response, next) => {
    const name = pagePath.exec(request.url ?? '')?.[1];
    if (name === undefined) return next();
    const file = pageFileOf(decodeURIComponent(name));
    const source = join(folder, file);
    if (!existsSync(source)) {
      response.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      return response.end(`This studio has no ${file}.`);
    }
    const html = await vite.transformIndexHtml(request.url, pageHtml(name, source));
    response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
    return response.end(html);
  };
  http.on('request', (request, response) =>
    answerPage(request, response, () => vite.middlewares(request, response)).catch(error => {
      response.writeHead(500, { 'Content-Type': 'text/plain; charset=utf-8' });
      response.end(String(error?.message ?? error));
    }));
  await new Promise((resolve, reject) => http.once('error', reject).listen(port, host, resolve));

  return {
    pageUrl: name => `http://${host}:${http.address().port}/pages/${encodeURIComponent(name)}/`,
    /** The hooks that a script in the studio exports, from its source as it was last saved. */
    async loadScript(file) {
      try {
        return { hooks: (await vite.ssrLoadModule(join(folder, file))).default };
      } catch (error) {
        throw new Error(`${file}: ${error.message}`, { cause: error });
      }
    },
    async close() {
      await vite.close();
      http.closeAllConnections();
      await new Promise(resolve => http.close(resolve));
    },
  };
}
