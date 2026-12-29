import { afterEach, describe, expect, it, vi } from 'vitest';
import { CallPeer } from '@/lib/call/peer';

describe('CallPeer.openMicrophone', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('lets the microphone go when the call ended while the browser was asking', async () => {
    const stop = vi.fn();
    let allow: (stream: unknown) => void = () => {};
    vi.stubGlobal('navigator', {
      mediaDevices: { getUserMedia: () => new Promise((resolve) => (allow = resolve)) },
    });
    const peer = new CallPeer([], {} as ConstructorParameters<typeof CallPeer>[1]);
    const opening = peer.openMicrophone();
    peer.close();
    allow({ getTracks: () => [{ stop }], getAudioTracks: () => [] });
    await opening;
    expect(stop).toHaveBeenCalledOnce();
  });
});
