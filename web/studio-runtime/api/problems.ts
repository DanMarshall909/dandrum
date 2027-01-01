// Shows the last mistake over a page. The server adds it to each page, so that it works when the page does not.
import { current, subscribe } from './link.ts';

export const problemId = 'dandrum-problem';
let dismissed: string | null = null;

function show(): void {
  const { problem } = current();
  let banner = document.getElementById(problemId);
  if (problem === null || problem === dismissed) return banner?.remove();
  dismissed = null;
  if (!banner) {
    banner = document.createElement('pre');
    banner.id = problemId;
    banner.title = 'Click to hide';
    banner.style.cssText = 'position:fixed;inset:auto 0 0 0;z-index:2147483647;margin:0;padding:12px 16px;white-space:pre-wrap;'
      + 'font:13px/1.4 ui-monospace,monospace;color:#fff;background:#8c1d18;cursor:pointer;max-height:40vh;overflow:auto';
    banner.onclick = () => {
      dismissed = current().problem;
      show();
    };
    document.body.append(banner);
  }
  if (banner.textContent !== problem) banner.textContent = problem;
}
subscribe(show);
show();
