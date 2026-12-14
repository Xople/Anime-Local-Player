'use strict';

// Keep HTML captions and controls inside the fullscreen element. On browsers
// without element fullscreen, expand that same element within the viewport.
const playerScreen = (() => {
  const frame = document.getElementById('screen');
  const video = frame.querySelector('video');
  const enter = document.getElementById('full');
  const back = document.getElementById('shrink');
  const current = () => document.fullscreenElement || document.webkitFullscreenElement;
  let nativeVideo = false;

  function update(expanded) {
    frame.classList.toggle('expanded', expanded);
    document.documentElement.classList.toggle('watching-full', expanded);
    video.dispatchEvent(new Event('screenmode'));
  }

  function exit() {
    if (!frame.classList.contains('expanded')) return;
    if (current() === frame) {
      const close = document.exitFullscreen || document.webkitExitFullscreen;
      close?.call(document)?.catch(() => {});
    }
    update(false);
  }

  enter.onclick = async () => {
    update(true);
    const request = frame.requestFullscreen || frame.webkitRequestFullscreen;
    try {
      await request?.call(frame);
    } catch {
      // The CSS layout already fills the visible page.
    }
    if (frame.classList.contains('expanded')) back.focus({ preventScroll: true });
  };
  back.onclick = () => {
    exit();
    enter.focus({ preventScroll: true });
  };
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape') exit();
  });
  for (const event of ['fullscreenchange', 'webkitfullscreenchange']) {
    document.addEventListener(event, () => {
      nativeVideo = current() === video;
      update(current() === frame);
    });
  }
  for (const event of ['webkitbeginfullscreen', 'webkitendfullscreen']) {
    video.addEventListener(event, () => {
      nativeVideo = event === 'webkitbeginfullscreen';
      video.dispatchEvent(new Event('screenmode'));
    });
  }
  window.addEventListener('pagehide', exit);
  return {
    exit,
    get expanded() { return frame.classList.contains('expanded') && !nativeVideo; },
    get nativeVideo() { return nativeVideo; },
  };
})();
