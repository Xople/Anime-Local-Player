'use strict';

const playerScreen = (() => {
  const frame = document.getElementById('screen');
  const video = frame.querySelector('video');
  const enter = document.getElementById('full');
  const back = document.getElementById('shrink');
  const current = () => document.fullscreenElement || document.webkitFullscreenElement;
  let nativeVideo = false;
  let attempt = 0;
  let hintTimer;
  const hint = document.createElement('span');
  hint.className = 'screen-hint';
  hint.setAttribute('role', 'status');
  frame.append(hint);

  function update(expanded, native = false) {
    nativeVideo = native;
    frame.classList.toggle('expanded', expanded);
    document.documentElement.classList.toggle('watching-full', expanded);
    hint.textContent = '';
    video.dispatchEvent(new Event('screenmode'));
  }

  function exit() {
    attempt++;
    if (current() === frame || current() === video) {
      const close = document.exitFullscreen || document.webkitExitFullscreen;
      close?.call(document)?.catch(() => {});
    } else if (nativeVideo && video.webkitDisplayingFullscreen) {
      video.webkitExitFullscreen?.();
    }
    update(false);
  }

  function useViewport() {
    update(true);
    back.focus({ preventScroll: true });
    hint.textContent = 'Layar penuh tidak tersedia. Video diperbesar di halaman ini.';
    clearTimeout(hintTimer);
    hintTimer = setTimeout(() => { hint.textContent = ''; }, 3600);
  }

  enter.onclick = async () => {
    const ticket = ++attempt;
    const webkitVideo = video.webkitEnterFullscreen || video.webkitEnterFullScreen;
    const nativeFirst = webkitVideo && (!document.fullscreenEnabled || !frame.requestFullscreen ||
      /iPhone|iPod/.test(navigator.userAgent));
    // Start in the tap handler. The system player needs the native caption
    // track before taking the video out of the page on iPhone.
    if (nativeFirst) {
      update(false, true);
      try {
        webkitVideo.call(video);
        return;
      } catch {
        update(false);
      }
    }

    const request = frame.requestFullscreen || frame.webkitRequestFullscreen;
    if (request) {
      try {
        if (frame.requestFullscreen) await frame.requestFullscreen({ navigationUI: 'hide' });
        else frame.webkitRequestFullscreen();
        if (ticket !== attempt) return;
        update(true);
        back.focus({ preventScroll: true });
        return;
      } catch {
        // Some engines allow fullscreen only on the media element.
      }
    }

    if (ticket !== attempt) return;
    update(false, true);
    try {
      if (webkitVideo && !nativeFirst) webkitVideo.call(video);
      else if (video.requestFullscreen) await video.requestFullscreen({ navigationUI: 'hide' });
      else if (video.webkitRequestFullscreen) video.webkitRequestFullscreen();
      else useViewport();
    } catch {
      if (ticket === attempt) useViewport();
    }
  };
  back.onclick = () => {
    exit();
    enter.focus({ preventScroll: true });
  };
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && frame.classList.contains('expanded')) exit();
  });
  for (const event of ['fullscreenchange', 'webkitfullscreenchange']) {
    document.addEventListener(event, () => update(current() === frame, current() === video));
  }
  video.addEventListener('webkitbeginfullscreen', () => update(false, true));
  video.addEventListener('webkitendfullscreen', () => update(false));
  video.addEventListener('webkitpresentationmodechanged', () => {
    if (current() !== frame) update(false, video.webkitPresentationMode === 'fullscreen');
  });
  window.addEventListener('pagehide', exit);
  return {
    exit,
    get expanded() { return frame.classList.contains('expanded') && !nativeVideo; },
    get nativeVideo() { return nativeVideo; },
  };
})();
