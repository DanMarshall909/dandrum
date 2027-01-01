import { createRoot } from 'react-dom/client';

// What the window shows. It may be closed and opened again while the studio plays, so it keeps nothing of the music.
createRoot(document.getElementById('root')!).render(
  <main>
    {(await import('../../starter/page.tsx')).diagnostics /* the example: delete this line with the starter folder */}
  </main>,
);
