import { PreviewClient } from './preview-client.mjs';
import { V3NativeClient } from './v3-native-client.mjs';

export function createTriggerClient() {
  const win = typeof window !== 'undefined' ? window : globalThis;
  if (win?.__DANDRUM_NATIVE__?.attachmentId) {
    return new V3NativeClient({ bootstrap: win.__DANDRUM_NATIVE__ });
  }
  return new PreviewClient();
}
