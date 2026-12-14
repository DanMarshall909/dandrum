export const V3_PROTOCOL_VERSION = 3;

export class TriggerFaultError extends Error {
  constructor(fault) {
    super(fault?.message ?? 'Host request rejected');
    this.name = 'TriggerFaultError';
    this.code = fault?.code ?? 'commandRejected';
    this.details = fault?.details ?? null;
    this.revision = fault?.revision;
    this.generation = fault?.generation;
  }
}

/** Named-JSON v3 IPC client over the native host bridge. */
export class V3NativeClient {
  constructor({ bootstrap, postMessage, timeoutMs = 10_000 } = {}) {
    const win = typeof window !== 'undefined' ? window : globalThis;
    this.bootstrap = bootstrap ?? win.__DANDRUM_NATIVE__;
    if (!this.bootstrap?.attachmentId) {
      throw new Error('Native bootstrap namespace is unavailable');
    }
    this.attachmentId = String(this.bootstrap.attachmentId);
    this.nextRequestId = BigInt(this.bootstrap.nextRequestId ?? '1');
    this.nextSessionRequestId = BigInt(1000);
    this.pending = new Map();
    this.timeoutMs = timeoutMs;
    this.postMessage =
      postMessage ??
      ((wire) => {
        if (typeof win.ipc?.postMessage === 'function') {
          win.ipc.postMessage(wire);
        } else if (typeof win.webkit?.messageHandlers?.ipc?.postMessage === 'function') {
          win.webkit.messageHandlers.ipc.postMessage(wire);
        } else if (typeof win.__JUCE__?.backend?.emitEvent === 'function') {
          win.__JUCE__.backend.emitEvent('triggerRequest', wire);
        } else if (typeof win.webkit?.messageHandlers?.dandrum?.postMessage === 'function') {
          win.webkit.messageHandlers.dandrum.postMessage(wire);
        } else {
          throw new Error('No native host postMessage channel registered');
        }
      });

    if (typeof win !== 'undefined') {
      win.__DANDRUM__ = win.__DANDRUM__ ?? {};
      const previousHandler = win.__DANDRUM__.receiveNativeMessage;
      win.__DANDRUM__.receiveNativeMessage = (rawFrame) => {
        this.handleRawFrame(rawFrame);
        if (typeof previousHandler === 'function' && previousHandler !== this.boundHandler) {
          previousHandler(rawFrame);
        }
      };
      this.boundHandler = win.__DANDRUM__.receiveNativeMessage;
    }
  }

  handleRawFrame(rawFrame) {
    const frame = typeof rawFrame === 'string' ? JSON.parse(rawFrame) : rawFrame;
    if (!frame || frame.version !== V3_PROTOCOL_VERSION) return;
    const entry = this.pending.get(String(frame.requestId));
    if (!entry) return;
    this.pending.delete(String(frame.requestId));
    clearTimeout(entry.timer);
    if (frame.status === 'ok') {
      entry.resolve(frame.result);
    } else {
      entry.reject(new TriggerFaultError(frame.error));
    }
  }

  request(method, params = {}) {
    const requestId = this.nextRequestId.toString();
    this.nextRequestId += 1n;
    const envelope = {
      version: V3_PROTOCOL_VERSION,
      attachmentId: this.attachmentId,
      requestId,
      method,
      params,
    };
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(requestId);
        reject(
          new TriggerFaultError({
            code: 'timeout',
            message: `Timed out waiting for ${method}`,
          }),
        );
      }, this.timeoutMs);
      this.pending.set(requestId, { resolve, reject, timer });
      this.postMessage(JSON.stringify(envelope));
    });
  }

  async getSession() {
    const res = await this.request('session.get', {});
    this.latestRevision = res?.connection?.revision ?? '0';
    return { mode: 'native', ...res };
  }

  getWaveform(sourceIndex = 0, buckets = 512) {
    return this.request('audio.getWaveform', { sourceIndex, channel: 0, buckets });
  }

  getTelemetry() {
    return this.request('telemetry.get', {});
  }

  beginGesture(parameterId, generation) {
    return this.request('parameter.beginGesture', { parameterId, generation });
  }

  setParameter(parameterId, normalizedValue, generation) {
    return this.request('parameter.set', { parameterId, normalizedValue, generation });
  }

  endGesture(parameterId, generation) {
    return this.request('parameter.endGesture', { parameterId, generation });
  }

  noteOn(note, velocity, generation) {
    return this.request('note.on', { note, velocity, generation });
  }

  noteOff(note, generation) {
    return this.request('note.off', { note, generation });
  }

  noteHeartbeat() {
    return this.request('note.heartbeat', {});
  }

  async undo() {
    const sessionRequestId = (this.nextSessionRequestId += 1n).toString();
    const res = await this.request('session.undo', {
      sessionRequestId,
      expectedRevision: this.latestRevision ?? '0',
    });
    await this.waitForJob(res.jobId);
    return this.getSession();
  }

  async redo() {
    const sessionRequestId = (this.nextSessionRequestId += 1n).toString();
    const res = await this.request('session.redo', {
      sessionRequestId,
      expectedRevision: this.latestRevision ?? '0',
    });
    await this.waitForJob(res.jobId);
    return this.getSession();
  }

  async applyPatch(yaml) {
    const sessionRequestId = (this.nextSessionRequestId += 1n).toString();
    const res = await this.request('session.applyPatch', {
      sessionRequestId,
      expectedRevision: this.latestRevision ?? '0',
      yaml,
    });
    await this.waitForJob(res.jobId);
    return this.getSession();
  }

  async waitForJob(jobId) {
    for (let attempt = 0; attempt < 120; attempt += 1) {
      const status = await this.request('session.jobStatus', { jobId });
      if (status.state === 'completed') return status;
      if (status.state === 'failed') {
        throw new TriggerFaultError({ code: 'jobFailed', message: status.error || 'Patch job failed' });
      }
      await new Promise((r) => setTimeout(r, 15));
    }
    throw new TriggerFaultError({ code: 'timeout', message: `Session job ${jobId} did not settle` });
  }
}
