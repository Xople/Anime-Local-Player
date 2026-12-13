import type { LibraryFolder } from '../types/folder';
import type { VideoItem } from '../types/video';

const natural = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });
const seasonFolder = /(?:^|\s|\()(?:season|s)[\s-]*(\d{1,2})\)?$/i;
const specialFolder = /^(?:specials?|extras?|bonus|ovas?|onas?|ncop|nced)(?:\b|$)/i;
const movieFolder = /^movies?$/i;
const technicalFolder = /^(?:\d{3,4}p|4k|(?:sub|dub)(?:bed)?|videos?|episodes?|part\s*\d+|cour\s*\d+|anime|downloads?|collection)$/i;
const multipartEpisode = /(?:^|\s)(?:s(?:eason)?\s*(\d{1,2})\s*e(?:pisode)?\s*|(\d{1,2})x)(\d{1,4})(?:v\d+)?\b/i;
const numberedEpisode = /(?:^|\s)(?:episodes?|eps?|e)\s*[-#]?\s*(\d{1,4})(?:v\d+)?\b|(?:^|\s)[-–]\s+(\d{1,4})(?:v\d+)?\b|#(\d{1,4})(?:v\d+)?\b/i;

export interface SeriesEpisode {
  video: VideoItem;
  season: number;
  number: number | null;
  special: boolean;
}

export interface LibrarySeries {
  id: string;
  folder: LibraryFolder;
  directory: string;
  title: string;
  film: boolean;
  episodes: SeriesEpisode[];
  lastWatched: SeriesEpisode | null;
  nextEpisode: SeriesEpisode | null;
  artworkVideo: VideoItem | null;
  finishedCount: number;
}

function cleanName(value: string): string {
  return value
    .replace(/\[[^\]]*\]/g, ' ')
    .replace(/[._]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

function episodeIdentity(video: VideoItem, folder: LibraryFolder) {
  const windows = /^[A-Z]:|^\\\\/i.test(folder.path);
  const normalize = (path: string) => windows ? path.replace(/\\/g, '/') : path;
  const sourcePath = normalize(folder.path).replace(/\/+$/, '');
  const videoPath = normalize(video.filePath);
  const isInsideSource = windows
    ? videoPath.toLowerCase().startsWith(sourcePath.toLowerCase() + '/')
    : videoPath.startsWith(sourcePath + '/');
  const parentParts = isInsideSource
    ? videoPath.slice(sourcePath.length + 1).split('/').slice(0, -1)
    : [];
  const parts = parentParts.map(cleanName);
  const seasonIndex = parts.findIndex((part) => seasonFolder.test(part));
  const specialIndex = parts.findIndex((part) => specialFolder.test(part));
  const boundary = [seasonIndex, specialIndex].filter((index) => index >= 0)
    .reduce((first, index) => Math.min(first, index), parts.length);
  const seriesIndex = parts.slice(0, boundary)
    .map((part) => !!part && !technicalFolder.test(part) && !movieFolder.test(part))
    .lastIndexOf(true);
  let directory = parentParts.slice(0, seriesIndex + 1).join('/');
  let directoryTitle = parts[seriesIndex];
  if (seasonIndex === boundary && seasonIndex >= 0) {
    const seasonName = parts[seasonIndex].replace(seasonFolder, '').trim();
    if (seasonName) {
      directory = parentParts.slice(0, seasonIndex + 1).join('/');
      directoryTitle = seasonName;
    }
  }

  const stem = cleanName(video.fileName.replace(/\.[^.]+$/, ''));
  const explicitSeason = stem.match(multipartEpisode);
  const explicitEpisode = stem.match(numberedEpisode);
  const leadingEpisode = stem.match(/^(\d{1,4})(?:v\d+)?\s+[-–]?\s*\D/i);
  const trailingEpisode = stem.match(/(?:^|\s)(\d{1,4})(?:v\d+)?(?:\s+(?:\(?\d{3,4}p\b.*|web(?:-?dl|rip)?\b.*|x26[45]\b.*))?$/i);
  const trailingNumber = trailingEpisode ? Number(trailingEpisode[1]) : null;
  const plausibleTrailing = trailingNumber !== null && trailingEpisode &&
    (trailingNumber < 1888 || trailingNumber > 2099) &&
    ((trailingEpisode.index ?? 0) > 0 || trailingNumber < 100 || trailingEpisode[1].startsWith('0'))
    ? trailingEpisode : null;
  const episodeMatch = explicitSeason ?? explicitEpisode ?? leadingEpisode ?? plausibleTrailing;
  const prefix = stem.slice(0, episodeMatch?.index ?? 0)
    .replace(seasonFolder, '').replace(/[\s-]+$/, '');
  const rootName = cleanName(folder.name);
  const fromDirectory = seasonIndex >= 0
    ? parts[seasonIndex].match(seasonFolder)?.[1]
    : rootName.match(seasonFolder)?.[1];
  const special = specialIndex >= 0 || /\b(?:ova|ona|special|ncop|nced)(?:\b|\d)/i.test(stem);
  const rawNumber = explicitSeason?.[3] ?? explicitEpisode?.slice(1).find(Boolean) ??
    leadingEpisode?.[1] ?? plausibleTrailing?.[1];
  const number = rawNumber === undefined
    ? (directoryTitle || seasonIndex >= 0 ? video.episodeNumber : null)
    : Number(rawNumber);
  const movie = parts.some((part) => movieFolder.test(part)) ||
    (!explicitSeason && !explicitEpisode && /\bmovie\b/i.test(stem));
  const episodic = !movie && (number !== null || seasonIndex >= 0 || special);
  const season = Number(explicitSeason?.[1] ?? explicitSeason?.[2] ?? fromDirectory ?? 1);
  const title = episodic ? (directoryTitle || prefix || rootName.replace(seasonFolder, '').trim() || folder.name) : (stem || video.title);
  const key = directoryTitle
    ? 'folder:' + directory.replace(seasonFolder, '')
    : prefix ? 'name:' + prefix.toLowerCase() : 'root';
  return {
    key: episodic ? key : 'video:' + video.id,
    title,
    standaloneTitle: stem || video.title,
    ambiguous: episodic && !explicitSeason && !explicitEpisode && !fromDirectory && !special,
    directory,
    film: !episodic,
    episode: { video, season, number, special: special || season === 0 },
  };
}

export function watchedTime(value: string | null): number {
  if (!value) return 0;
  const timestamp = /^\d{4}-\d{2}-\d{2} /.test(value) ? value.replace(' ', 'T') + 'Z' : value;
  return Date.parse(timestamp) || 0;
}

export function buildSeriesCatalog(folders: LibraryFolder[], videos: VideoItem[]): LibrarySeries[] {
  const sources = new Map(folders.map((folder) => [folder.id, folder]));
  const series = new Map<string, LibrarySeries>();
  const ambiguousTitles = new Map<string, string>();
  for (const video of videos) {
    const folder = sources.get(video.folderId);
    if (!folder) continue;
    const entry = episodeIdentity(video, folder);
    const id = folder.id + ':' + entry.key;
    const existing = series.get(id);
    if (existing) {
      existing.episodes.push(entry.episode);
      ambiguousTitles.delete(id);
    } else {
      series.set(id, {
        id, folder, directory: entry.directory, title: entry.title, film: entry.film,
        episodes: [entry.episode], lastWatched: null, nextEpisode: null,
        artworkVideo: null, finishedCount: 0,
      });
      if (entry.ambiguous) ambiguousTitles.set(id, entry.standaloneTitle);
    }
  }

  for (const show of series.values()) {
    const standaloneTitle = ambiguousTitles.get(show.id);
    if (standaloneTitle) {
      show.title = standaloneTitle;
      show.film = true;
    }
    show.episodes.sort((left, right) =>
      Number(left.special) - Number(right.special) || left.season - right.season ||
      (left.number ?? Infinity) - (right.number ?? Infinity) ||
      (sameEpisode(left, right) ? left.video.fileName.length - right.video.fileName.length : 0) ||
      natural.compare(left.video.fileName, right.video.fileName) || left.video.id - right.video.id,
    );
    let latestTime = 0;
    for (const episode of show.episodes) {
      const video = episode.video;
      if (video.isMissing) continue;
      show.finishedCount += Number(video.isFinished);
      const time = watchedTime(video.lastWatchedAt);
      if (time > latestTime) {
        show.lastWatched = episode;
        latestTime = time;
      }
    }
    show.nextEpisode = getSeriesNextAction(show, false);
    show.artworkVideo = [show.nextEpisode?.video, show.lastWatched?.video]
      .find((video) => video?.thumbnailPath) ??
      show.episodes.find(({ video }) => !video.isMissing && video.thumbnailPath)?.video ?? null;
  }
  return [...series.values()].sort((left, right) => natural.compare(left.title, right.title));
}

export function getSeriesNextAction(series: LibrarySeries, skipFiller: boolean): SeriesEpisode | null {
  const available = series.episodes.filter(({ video }) => !video.isMissing && (!skipFiller || !video.isFiller));
  const last = series.lastWatched;
  if (last) {
    if (!last.video.isFinished && available.includes(last)) return last;
    const next = series.episodes.slice(series.episodes.indexOf(last) + 1)
      .find((episode) => episode.special === last.special && !episode.video.isFinished &&
        !episode.video.isMissing && (!skipFiller || !episode.video.isFiller) &&
        !sameEpisode(episode, last));
    if (next) return next;
  }
  return available.find(({ video, special }) => !video.isFinished && !special) ??
    available.find(({ video }) => !video.isFinished) ??
    (last && available.includes(last) ? last : available[0]) ?? null;
}

function sameEpisode(left: SeriesEpisode, right: SeriesEpisode): boolean {
  return left.number !== null && left.season === right.season && left.number === right.number;
}

export function getNextPlaybackVideo(
  series: LibrarySeries | undefined,
  currentVideoId: number,
  skipFiller: boolean,
): VideoItem | null {
  if (!series || series.film) return null;
  const currentIndex = series.episodes.findIndex(({ video }) => video.id === currentVideoId);
  if (currentIndex < 0 || series.episodes[currentIndex].special) return null;
  return nextEpisodeAt(series, currentIndex, skipFiller);
}

export function nextEpisodeAt(series: LibrarySeries, index: number, skipFiller: boolean): VideoItem | null {
  const current = series.episodes[index];
  if (series.film || !current || current.special) return null;
  for (let i = index + 1; i < series.episodes.length; i++) {
    const candidate = series.episodes[i];
    if (candidate.special) break;
    if (candidate.video.isMissing || (skipFiller && candidate.video.isFiller)) continue;
    if (!sameEpisode(candidate, current)) return candidate.video;
  }
  return null;
}

export function episodeLabel(series: LibrarySeries, episode: SeriesEpisode): string {
  if (series.film) return 'Film';
  if (episode.special) return episode.number === null ? 'Special' : 'Special ' + episode.number;
  if (episode.number === null) return 'Season ' + episode.season;
  return 'S' + episode.season + ' E' + episode.number;
}
