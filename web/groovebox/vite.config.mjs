import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import { fontLicenseBanner } from '../shared/font-licenses.mjs';
import { sourceHashPlugin } from '../../scripts/page-source-hash.mjs';

export default defineConfig({
  // The record of what the built files were made from, which the `page-builds-current` check reads.
  plugins: [react(), sourceHashPlugin()],
  base: '/',
  build: {
    assetsInlineLimit: Infinity,
    assetsDir: '',
    rollupOptions: {
      output: {
        banner: fontLicenseBanner,
        entryFileNames: 'app.js',
        assetFileNames: 'app[extname]',
      },
    },
  },
});
