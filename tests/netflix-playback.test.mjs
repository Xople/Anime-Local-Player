import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { test } from 'node:test';
import assert from 'node:assert/strict';

const script = readFileSync(new URL('../src-tauri/src/commands/netflix_playback.js', import.meta.url), 'utf8');
function player(pathname = '/watch/123', origin = 'https://www.netflix.com', withCadmium = true) {
  let directTimeWrites = 0;
  let currentTime = 12;
  const seeks = [];
  const video = {
    readyState: 4, duration: 600, playbackRate: 1, paused: false, clientWidth: 900,
    get currentTime() { return currentTime; },
    set currentTime(value) { directTimeWrites++; currentTime = value; },
    pause() { this.paused = true; },
    async play() { this.paused = false; },
  };
  const cadmium = {
    seek(ms) { seeks.push(ms); currentTime = ms / 1000; },
    pause() { video.paused = true; },
    play() { video.paused = false; },
    getBusy() { return false; },
  };
  const netflix = withCadmium ? {
    appContext: {
      state: {
        playerApp: {
          getAPI: () => ({
            videoPlayer: {
              getAllPlayerSessionIds: () => ['watch-123'],
              getVideoPlayerBySessionId: id => (id === 'watch-123' ? cadmium : null),
            },
          }),
        },
      },
    },
  } : undefined;
  const document = { querySelectorAll: selector => {
    assert.equal(selector, 'video');
    return [video];
  } };
  const sample = target => runInNewContext('(' + script + ')(target)', {
    target, location: { pathname, origin }, document, netflix,
  });
  return { video, seeks, sample, get directTimeWrites() { return directTimeWrites; } };
}
const target = { episode: '123', time: 45, paused: true, rate: 1.25, duration: 600 };

test('login, browse and unrelated origins have no controls', () => {
  for (const page of [player('/login'), player('/browse'), player('/watch/123', 'https://example.org')]) {
    assert.equal(page.sample(target), null);
    assert.equal(page.video.currentTime, 12);
  }
});

test('controls only apply to the same episode and duration via Cadmium seek', () => {
  const page = player();
  const { video, sample, seeks } = page;
  sample({ ...target, episode: '456' });
  sample({ ...target, duration: 30 });
  assert.equal(video.currentTime, 12);
  assert.equal(video.paused, false);
  assert.deepEqual({ ...sample(target) }, target);
  assert.deepEqual(seeks, [45000]);
  assert.equal(page.directTimeWrites, 0);
  sample({ ...target, paused: false });
  assert.equal(video.paused, false);
});

test('never mutates video.currentTime directly if Cadmium API is unavailable', () => {
  const page = player('/watch/123', 'https://www.netflix.com', false);
  page.sample(target);
  assert.equal(page.directTimeWrites, 0);
  assert.equal(page.video.currentTime, 12);
  assert.equal(page.video.paused, true);
});

test('buffering host reports pause without pausing the host player', () => {
  const { video, sample } = player();
  video.readyState = 2;
  assert.equal(sample(null).paused, true);
  assert.equal(video.paused, false);
  video.clientWidth = 0;
  assert.equal(sample(null), null);
});
