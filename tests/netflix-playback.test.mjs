import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { test } from 'node:test';
import assert from 'node:assert/strict';

const script = readFileSync(new URL('../src-tauri/src/commands/netflix_playback.js', import.meta.url), 'utf8');
function player(pathname = '/watch/123', origin = 'https://www.netflix.com') {
  const video = {
    readyState: 4, duration: 600, currentTime: 12, playbackRate: 1, paused: false, clientWidth: 900,
    pause() { this.paused = true; },
    async play() { this.paused = false; },
  };
  const document = { querySelectorAll: selector => {
    assert.equal(selector, 'video');
    return [video];
  } };
  const sample = target => runInNewContext('(' + script + ')(target)', {
    target, location: { pathname, origin }, document,
  });
  return { video, sample };
}
const target = { episode: '123', time: 45, paused: true, rate: 1.25, duration: 600 };

test('login, browse and unrelated origins have no controls', () => {
  for (const page of [player('/login'), player('/browse'), player('/watch/123', 'https://example.org')]) {
    assert.equal(page.sample(target), null);
    assert.equal(page.video.currentTime, 12);
  }
});

test('controls only apply to the same episode and duration', () => {
  const { video, sample } = player();
  sample({ ...target, episode: '456' });
  sample({ ...target, duration: 30 });
  assert.equal(video.currentTime, 12);
  assert.equal(video.paused, false);
  assert.deepEqual({ ...sample(target) }, target);
  sample({ ...target, paused: false });
  assert.equal(video.paused, false);
});

test('buffering host reports pause without pausing the host player', () => {
  const { video, sample } = player();
  video.readyState = 2;
  assert.equal(sample(null).paused, true);
  assert.equal(video.paused, false);
  video.clientWidth = 0;
  assert.equal(sample(null), null);
});
