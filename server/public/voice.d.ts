export interface VoiceState {
  live: boolean;
  pending: boolean;
  error: string;
  blocked: boolean;
  connected: number;
  total: number;
  failed: boolean;
}
export interface Signal { type: 'voice'; to: string; action: string; sdp: string }
export class PartyVoice {
  constructor(send: (packet: Signal) => void, update: (state: VoiceState) => void, internet?: boolean);
  receive(packet: { from: string; action: string; sdp?: string }): Promise<void>;
  toggle(): Promise<void>;
  resume(): void;
  drop(id: string): void;
  close(): void;
}
