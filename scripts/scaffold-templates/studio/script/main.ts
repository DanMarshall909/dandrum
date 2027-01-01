import { studio } from '@dandrum/studio';

// What the studio plays and does, as hooks that the host calls. AGENTS.md says which there are.
export default studio({
  ...(await import('../starter/script.ts')).hooks, // the example: delete this line with the starter folder
});
