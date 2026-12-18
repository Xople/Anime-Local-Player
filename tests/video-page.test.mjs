import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { canInspectPage, isVjobaio } from '../src/services/videoStream.ts';

const script = readFileSync(new URL('../src-tauri/src/commands/video_page.js', import.meta.url), 'utf8');
function find({ item, videos = [], resources = [], meta = [] } = {}) {
  return vm.runInNewContext(script, {
    URL,
    window: { jwplayer: () => ({ getPlaylistItem: () => item }) },
    document: {
      baseURI: 'https://player.example.org/embed/123',
      querySelectorAll: selector => selector === 'video' ? videos : meta,
    },
    performance: { getEntriesByType: () => resources },
  });
}

test('Vjobaio embeds are automatic, other web pages use explicit detection', () => {
  const embed = new URL('https://vjobaio.com/e/YbaPVBzgOJxz0');
  assert.equal(isVjobaio(embed), true);
  assert.equal(canInspectPage(embed), false);
  assert.equal(isVjobaio(new URL('https://vjobaio.com.example.org/e/123')), false);
  assert.equal(canInspectPage(new URL('https://player.example.org/embed/123')), true);
  for (const url of ['https://youtu.be/abc', 'https://sixma.cloud/d/abc', 'https://cdn.example.org/live.m3u8?token=x']) {
    assert.equal(canInspectPage(new URL(url)), false);
  }
});

test('JW Player playlist takes precedence over individual rendition requests', () => {
  assert.equal(find({ item: { file: '/master.m3u8?key=abc' }, resources: [{ name: '/low.m3u8' }] }),
    'https://player.example.org/master.m3u8?key=abc');
});

test('finds HTML video sources, metadata and HLS behind a blob', () => {
  const video = { currentSrc: 'blob:https://player.example.org/123', querySelectorAll: () => [] };
  assert.equal(find({ videos: [video], resources: [{ name: '/master.m3u8' }] }), 'https://player.example.org/master.m3u8');
  assert.equal(find({ videos: [{ ...video, querySelectorAll: () => [{ src: '/clip.webm' }] }] }), 'https://player.example.org/clip.webm');
  assert.equal(find({ meta: [{ content: '/movie.mp4' }] }), 'https://player.example.org/movie.mp4');
  assert.equal(find({ item: { file: 'javascript:alert(1)' }, videos: [video] }), null);
});
