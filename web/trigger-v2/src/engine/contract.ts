export type ValueType = 'float' | 'int' | 'bool' | 'enum';
export type UpdateTiming = 'audioRate' | 'realtime' | 'noteOn' | 'structural';

export interface ParameterMetadata {
  id: string;
  name: string;
  normalisedValue: number;
  normalisedDefaultValue: number;
  minValue: number;
  maxValue: number;
  scope?: 'instrument' | 'sampleGroup';
  hostSlot?: number;
  valueType: ValueType;
  unit: string;
  domain?: string;
  editScope?: string;
  eligibility?: string;
  updateTiming: UpdateTiming;
  step?: number;
  enumValues?: string[];
  moduleId?: string;
  controlGroup?: number;
}

export interface LatencyContributor {
  nodeId: string;
  definition: string;
  regionPath?: string;
  ownSamples: number;
  accumulatedSamples: number;
  samples: number;
  ms: number;
  criticalPath: boolean;
}

export interface LatencyCompensation {
  regionPath?: string;
  fromNode: string;
  toNode?: string;
  rootPort?: string;
  delaySamples: number;
  ms: number;
}

export interface LatencyReport {
  totalSamples: number;
  sampleRateHz: number;
  totalMs: number;
  contributors: LatencyContributor[];
  compensations: LatencyCompensation[];
}

export interface WaveformBucket {
  startFrame: string;
  endFrame: string;
  min: number;
  max: number;
}

export interface WaveformResponse {
  sourceIndex: number;
  channel: number;
  sampleRateHz: number;
  channelCount: number;
  frameCount: string;
  startFrame: string;
  endFrame: string;
  buckets: WaveformBucket[];
}

export interface TelemetrySnapshot {
  outputPeaksDb: [number, number];
  latency: LatencyReport;
  generation: number;
  revision: string;
  jobActive: boolean;
}

export interface StructuredFault {
  id?: string;
  timestamp?: string;
  code: string;
  message: string;
  details?: unknown;
  revision?: string;
  generation?: number;
}

export interface SampleRegionDto {
  id: string;
  startFrame: string;
  endFrame: string;
  loop?: {
    mode: string;
    startFrame: string;
    endFrame: string;
    crossfadeMs?: number;
  };
}

export interface SampleSourceDto {
  id: string;
  name?: string;
  sampleRateHz: number;
  channelCount: number;
  frameCount: string;
  regions: SampleRegionDto[];
}

export interface SampleMapDto {
  id: string;
  zones: Array<{
    id: string;
    sourceIndex: number;
    regionIndex: number;
    startFrame: string;
    endFrame: string;
    keyLow: number;
    keyHigh: number;
  }>;
}

export interface SessionSnapshot {
  mode: 'native' | 'preview';
  yaml: string;
  document: {
    generation: number;
    instrumentId: string;
    moduleType?: string;
    parameters: ParameterMetadata[];
    sources: SampleSourceDto[];
    maps: SampleMapDto[];
    latency: LatencyReport;
  };
  connection: {
    revision: string;
    history: {
      undoCount: number;
      redoCount: number;
    };
  };
}

export interface TriggerClient {
  getSession(): Promise<SessionSnapshot>;
  getWaveform(sourceIndex?: number, buckets?: number): Promise<WaveformResponse>;
  getTelemetry(): Promise<TelemetrySnapshot>;
  beginGesture(parameterId: string, generation: number): Promise<void>;
  setParameter(parameterId: string, normalizedValue: number, generation: number): Promise<void>;
  endGesture(parameterId: string, generation: number): Promise<void>;
  noteOn(note: number, velocity: number, generation: number): Promise<void>;
  noteOff(note: number, generation: number): Promise<void>;
  noteHeartbeat(): Promise<void>;
  undo(): Promise<SessionSnapshot>;
  redo(): Promise<SessionSnapshot>;
  loadSampleFile?(file: File): Promise<SessionSnapshot>;
  updateRegion?(patch: {
    startFrame?: number;
    endFrame?: number;
    loopEnabled?: boolean;
    loopStartFrame?: number;
    loopEndFrame?: number;
  }): Promise<SessionSnapshot>;
  snapFrame?(targetFrame: number, minFrame: number, maxFrame: number): number;
  toggleLatencySimulation?(enabled: boolean): Promise<SessionSnapshot>;
}
