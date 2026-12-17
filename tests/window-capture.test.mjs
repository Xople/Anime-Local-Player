import { test } from 'node:test';
import assert from 'node:assert/strict';
import { pickWindow } from '../src/services/windowCapture.ts';

function source(displaySurface) {
  const video = { readyState: 'live', getSettings: () => ({ displaySurface }) };
  const audio = { readyState: 'live' };
  const tracks = [video, audio];
  for (const track of tracks) track.stop = () => { track.readyState = 'ended'; };
  return {
    getVideoTracks: () => [video],
    getTracks: () => tracks,
    stopped: () => tracks.every(track => track.readyState === 'ended'),
  };
}

function picker(t, stream) {
  const original = Object.getOwnPropertyDescriptor(navigator, 'mediaDevices');
  Object.defineProperty(navigator, 'mediaDevices', {
    configurable: true,
    value: {
      async getDisplayMedia(options) {
        assert.equal(options.video.displaySurface, 'window');
        assert.equal(options.video.width.max, 1920);
        assert.equal(options.video.height.max, 1080);
        assert.equal(options.video.frameRate.max, 60);
        assert.equal(options.audio.echoCancellation, false);
        assert.equal(options.audio.noiseSuppression, false);
        assert.equal(options.audio.autoGainControl, false);
        assert.equal(options.audio.restrictOwnAudio, false);
        assert.equal(options.systemAudio, 'exclude');
        assert.equal(options.windowAudio, 'window');
        return stream;
      },
    },
  });
  t.after(() => {
    if (original) Object.defineProperty(navigator, 'mediaDevices', original);
    else delete navigator.mediaDevices;
  });
}

test('only a live single window is eligible for preview', async t => {
  for (const type of ['monitor', 'browser', undefined, 'window']) {
    await t.test(String(type), async t => {
      const stream = source(type);
      if (type === 'window') stream.getVideoTracks()[0].readyState = 'ended';
      picker(t, stream);
      await assert.rejects(pickWindow(new AbortController().signal), /single window/);
      assert.ok(stream.stopped());
    });
  }
});

test('leaving during the picker stops every late track', async t => {
  const stream = source('window');
  picker(t, stream);
  const capture = new AbortController();
  const pending = pickWindow(capture.signal);
  capture.abort();
  assert.equal(await pending, undefined);
  assert.ok(stream.stopped());
});

test('ending a preview or live share releases video and audio', async t => {
  const stream = source('window');
  picker(t, stream);
  const capture = new AbortController();
  assert.equal(await pickWindow(capture.signal), stream);
  assert.equal(stream.getVideoTracks()[0].contentHint, 'motion');
  assert.ok(!stream.stopped());
  capture.abort();
  assert.ok(stream.stopped());
});
