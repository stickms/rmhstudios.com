import type { TFunction } from 'i18next';
import type { Group } from '@/lib/toolbox/metadata/session';
import type { Family, FieldId, FileInfo } from '@/lib/toolbox/metadata/types';
import { formatClock } from '@/lib/toolbox/convert/settings';
import type { Failure } from './save';

/** The metadata editor's words, through `t()` in the `toolbox` namespace. */

const NS = 'toolbox';

/** A field's name, in the words its kind of file uses: the same tag is a track's artist and a book's author. */
export function fieldLabel(t: TFunction, field: FieldId, family: Family): string {
  switch (field) {
    case 'title':
      return t('md-f-title', { ns: NS, defaultValue: 'Title' });
    case 'artist':
      switch (family) {
        case 'audio':
          return t('md-f-artist', { ns: NS, defaultValue: 'Artist' });
        case 'video':
          return t('md-f-cast', { ns: NS, defaultValue: 'Artist or cast' });
        case 'image':
          return t('md-f-photographer', { ns: NS, defaultValue: 'Photographer' });
        case 'comic':
          return t('md-f-writer', { ns: NS, defaultValue: 'Writer' });
        default:
          return t('md-f-author', { ns: NS, defaultValue: 'Author' });
      }
    case 'date':
      return family === 'audio' || family === 'video'
        ? t('md-f-released', { ns: NS, defaultValue: 'Released' })
        : family === 'image'
          ? t('md-f-taken', { ns: NS, defaultValue: 'Date taken' })
          : family === 'document'
            ? t('md-f-created', { ns: NS, defaultValue: 'Created' })
            : t('md-f-published', { ns: NS, defaultValue: 'Published' });
    case 'genre':
      return t('md-f-genre', { ns: NS, defaultValue: 'Genre' });
    case 'description':
      return t('md-f-description', { ns: NS, defaultValue: 'Description' });
    case 'longDescription':
      return t('md-f-long-description', { ns: NS, defaultValue: 'Long description' });
    case 'comment':
      return t('md-f-comment', { ns: NS, defaultValue: 'Comment' });
    case 'copyright':
      return t('md-f-copyright', { ns: NS, defaultValue: 'Copyright' });
    case 'publisher':
      return family === 'audio' ? t('md-f-label', { ns: NS, defaultValue: 'Label' }) : t('md-f-publisher', { ns: NS, defaultValue: 'Publisher' });
    case 'language':
      return t('md-f-language', { ns: NS, defaultValue: 'Language' });
    case 'keywords':
      return t('md-f-keywords', { ns: NS, defaultValue: 'Keywords' });
    case 'titleSort':
      return t('md-f-title-sort', { ns: NS, defaultValue: 'Sort title' });
    case 'rating':
      return t('md-f-rating', { ns: NS, defaultValue: 'Rating' });
    case 'url':
      return t('md-f-url', { ns: NS, defaultValue: 'Web page' });
    case 'album':
      return t('md-f-album', { ns: NS, defaultValue: 'Album' });
    case 'albumArtist':
      return t('md-f-album-artist', { ns: NS, defaultValue: 'Album artist' });
    case 'track':
      return t('md-f-track', { ns: NS, defaultValue: 'Track' });
    case 'trackTotal':
      return t('md-f-track-total', { ns: NS, defaultValue: 'Tracks on disc' });
    case 'disc':
      return t('md-f-disc', { ns: NS, defaultValue: 'Disc' });
    case 'discTotal':
      return t('md-f-disc-total', { ns: NS, defaultValue: 'Discs' });
    case 'discSubtitle':
      return t('md-f-disc-subtitle', { ns: NS, defaultValue: 'Disc title' });
    case 'composer':
      return t('md-f-composer', { ns: NS, defaultValue: 'Composer' });
    case 'lyricist':
      return t('md-f-lyricist', { ns: NS, defaultValue: 'Lyricist' });
    case 'conductor':
      return t('md-f-conductor', { ns: NS, defaultValue: 'Conductor' });
    case 'remixer':
      return t('md-f-remixer', { ns: NS, defaultValue: 'Remixer' });
    case 'grouping':
      return t('md-f-grouping', { ns: NS, defaultValue: 'Grouping' });
    case 'bpm':
      return t('md-f-bpm', { ns: NS, defaultValue: 'BPM' });
    case 'key':
      return t('md-f-key', { ns: NS, defaultValue: 'Musical key' });
    case 'mood':
      return t('md-f-mood', { ns: NS, defaultValue: 'Mood' });
    case 'catalog':
      return t('md-f-catalog', { ns: NS, defaultValue: 'Catalog number' });
    case 'isrc':
      return t('md-f-isrc', { ns: NS, defaultValue: 'ISRC' });
    case 'barcode':
      return t('md-f-barcode', { ns: NS, defaultValue: 'Barcode' });
    case 'encodedBy':
      return t('md-f-encoded-by', { ns: NS, defaultValue: 'Encoded by' });
    case 'lyrics':
      return t('md-f-lyrics', { ns: NS, defaultValue: 'Lyrics' });
    case 'compilation':
      return t('md-f-compilation', { ns: NS, defaultValue: 'Compilation' });
    case 'originalDate':
      return t('md-f-original-date', { ns: NS, defaultValue: 'First released' });
    case 'artistSort':
      return t('md-f-artist-sort', { ns: NS, defaultValue: 'Sort artist' });
    case 'albumSort':
      return t('md-f-album-sort', { ns: NS, defaultValue: 'Sort album' });
    case 'albumArtistSort':
      return t('md-f-album-artist-sort', { ns: NS, defaultValue: 'Sort album artist' });
    case 'composerSort':
      return t('md-f-composer-sort', { ns: NS, defaultValue: 'Sort composer' });
    case 'narrator':
      return t('md-f-narrator', { ns: NS, defaultValue: 'Narrator' });
    case 'series':
      return t('md-f-series', { ns: NS, defaultValue: 'Series' });
    case 'seriesIndex':
      return family === 'comic' ? t('md-f-issue', { ns: NS, defaultValue: 'Issue' }) : t('md-f-series-index', { ns: NS, defaultValue: 'Number in series' });
    case 'show':
      return t('md-f-show', { ns: NS, defaultValue: 'Show' });
    case 'season':
      return t('md-f-season', { ns: NS, defaultValue: 'Season' });
    case 'episode':
      return t('md-f-episode', { ns: NS, defaultValue: 'Episode' });
    case 'network':
      return t('md-f-network', { ns: NS, defaultValue: 'Network' });
    case 'director':
      return t('md-f-director', { ns: NS, defaultValue: 'Director' });
    case 'mediaKind':
      return t('md-f-media-kind', { ns: NS, defaultValue: 'Kind' });
    case 'authorSort':
      return t('md-f-author-sort', { ns: NS, defaultValue: 'Sort author' });
    case 'isbn':
      return t('md-f-isbn', { ns: NS, defaultValue: 'ISBN' });
    case 'translator':
      return t('md-f-translator', { ns: NS, defaultValue: 'Translator' });
    case 'illustrator':
      return t('md-f-illustrator', { ns: NS, defaultValue: 'Illustrator' });
    case 'volume':
      return t('md-f-volume', { ns: NS, defaultValue: 'Volume' });
    case 'issueCount':
      return t('md-f-issue-count', { ns: NS, defaultValue: 'Issues in all' });
    case 'penciller':
      return t('md-f-penciller', { ns: NS, defaultValue: 'Penciller' });
    case 'inker':
      return t('md-f-inker', { ns: NS, defaultValue: 'Inker' });
    case 'colorist':
      return t('md-f-colorist', { ns: NS, defaultValue: 'Colorist' });
    case 'letterer':
      return t('md-f-letterer', { ns: NS, defaultValue: 'Letterer' });
    case 'coverArtist':
      return t('md-f-cover-artist', { ns: NS, defaultValue: 'Cover artist' });
    case 'editor':
      return t('md-f-editor', { ns: NS, defaultValue: 'Editor' });
    case 'ageRating':
      return t('md-f-age-rating', { ns: NS, defaultValue: 'Age rating' });
    case 'manga':
      return t('md-f-manga', { ns: NS, defaultValue: 'Manga' });
    case 'subject':
      return t('md-f-subject', { ns: NS, defaultValue: 'Subject' });
    case 'category':
      return t('md-f-category', { ns: NS, defaultValue: 'Category' });
    case 'company':
      return t('md-f-company', { ns: NS, defaultValue: 'Company' });
    case 'manager':
      return t('md-f-manager', { ns: NS, defaultValue: 'Manager' });
    case 'lastModifiedBy':
      return t('md-f-last-modified-by', { ns: NS, defaultValue: 'Last changed by' });
    case 'modified':
      return t('md-f-modified', { ns: NS, defaultValue: 'Changed' });
    case 'software':
      return t('md-f-software', { ns: NS, defaultValue: 'Made with' });
    case 'producer':
      return t('md-f-producer', { ns: NS, defaultValue: 'PDF producer' });
    case 'make':
      return t('md-f-make', { ns: NS, defaultValue: 'Camera make' });
    case 'model':
      return t('md-f-model', { ns: NS, defaultValue: 'Camera model' });
    case 'lens':
      return t('md-f-lens', { ns: NS, defaultValue: 'Lens' });
    case 'gps':
      return t('md-f-gps', { ns: NS, defaultValue: 'Location' });
    case 'altitude':
      return t('md-f-altitude', { ns: NS, defaultValue: 'Altitude (m)' });
  }
}

export interface Choice {
  value: string;
  label: string;
}

/** What a field with set answers can hold, or null for one that takes text. The names of age ratings are ComicInfo's own. */
export function fieldChoices(t: TFunction, field: FieldId): Choice[] | null {
  const yes = t('md-yes', { ns: NS, defaultValue: 'Yes' });
  const no = t('md-no', { ns: NS, defaultValue: 'No' });
  switch (field) {
    case 'compilation':
      return [{ value: '1', label: yes }];
    case 'rating':
      return ['1', '2', '3', '4', '5'].map((value) => ({ value, label: t('md-stars', { ns: NS, count: Number(value), defaultValue_one: '{{count}} star', defaultValue_other: '{{count}} stars' }) }));
    case 'mediaKind':
      return [
        { value: '9', label: t('md-kind-movie', { ns: NS, defaultValue: 'Film' }) },
        { value: '10', label: t('md-kind-tv', { ns: NS, defaultValue: 'TV episode' }) },
        { value: '6', label: t('md-kind-music-video', { ns: NS, defaultValue: 'Music video' }) },
        { value: '1', label: t('md-kind-music', { ns: NS, defaultValue: 'Music' }) },
        { value: '2', label: t('md-kind-audiobook', { ns: NS, defaultValue: 'Audiobook' }) },
        { value: '21', label: t('md-kind-podcast', { ns: NS, defaultValue: 'Podcast' }) },
        { value: '0', label: t('md-kind-home', { ns: NS, defaultValue: 'Home video' }) },
      ];
    case 'manga':
      return [
        { value: 'Yes', label: yes },
        { value: 'YesAndRightToLeft', label: t('md-manga-rtl', { ns: NS, defaultValue: 'Yes, read right to left' }) },
        { value: 'No', label: no },
      ];
    case 'ageRating':
      return ['Everyone', 'Everyone 10+', 'Teen', 'Mature 17+', 'Adults Only 18+', 'G', 'PG', 'MA15+', 'M', 'R18+', 'X18+', 'Kids to Adults', 'Early Childhood', 'Rating Pending'].map((value) => ({ value, label: value }));
    default:
      return null;
  }
}

/** What is wrong with a typed value, and how to put it right. */
export function fieldProblem(t: TFunction, kind: 'date' | 'place' | 'required'): string {
  switch (kind) {
    case 'date':
      return t('md-bad-date', { ns: NS, defaultValue: 'Write a year or a date like 2024-03-09.' });
    case 'place':
      return t('md-bad-place', { ns: NS, defaultValue: 'Write a latitude and longitude, like 40.7128, -74.006.' });
    case 'required':
      return t('md-required', { ns: NS, defaultValue: 'A book has to have this, so an empty one is not saved.' });
  }
}

/** Picture types, in ID3's numbers. */
export function pictureTypes(t: TFunction): Choice[] {
  return [
    { value: '3', label: t('md-pic-front', { ns: NS, defaultValue: 'Front cover' }) },
    { value: '4', label: t('md-pic-back', { ns: NS, defaultValue: 'Back cover' }) },
    { value: '5', label: t('md-pic-leaflet', { ns: NS, defaultValue: 'Booklet page' }) },
    { value: '6', label: t('md-pic-media', { ns: NS, defaultValue: 'Disc' }) },
    { value: '8', label: t('md-pic-artist', { ns: NS, defaultValue: 'Artist' }) },
    { value: '0', label: t('md-pic-other', { ns: NS, defaultValue: 'Other' }) },
  ];
}

export function familyLabel(t: TFunction, family: Family): string {
  switch (family) {
    case 'audio':
      return t('md-family-audio', { ns: NS, defaultValue: 'Music and sound' });
    case 'video':
      return t('md-family-video', { ns: NS, defaultValue: 'Videos' });
    case 'image':
      return t('md-family-image', { ns: NS, defaultValue: 'Pictures' });
    case 'book':
      return t('md-family-book', { ns: NS, defaultValue: 'Books' });
    case 'comic':
      return t('md-family-comic', { ns: NS, defaultValue: 'Comics' });
    case 'document':
      return t('md-family-document', { ns: NS, defaultValue: 'Documents' });
  }
}

/** How many files a group holds, in the word for them. */
export function countLabel(t: TFunction, family: Group['family'], count: number): string {
  switch (family) {
    case 'audio':
      return t('md-count-tracks', { ns: NS, count, defaultValue_one: '{{count}} track', defaultValue_other: '{{count}} tracks' });
    case 'video':
      return t('md-count-videos', { ns: NS, count, defaultValue_one: '{{count}} video', defaultValue_other: '{{count}} videos' });
    case 'image':
      return t('md-count-pictures', { ns: NS, count, defaultValue_one: '{{count}} picture', defaultValue_other: '{{count}} pictures' });
    case 'book':
      return t('md-count-books', { ns: NS, count, defaultValue_one: '{{count}} book', defaultValue_other: '{{count}} books' });
    case 'comic':
      return t('md-count-comics', { ns: NS, count, defaultValue_one: '{{count}} comic', defaultValue_other: '{{count}} comics' });
    case 'document':
      return t('md-count-documents', { ns: NS, count, defaultValue_one: '{{count}} document', defaultValue_other: '{{count}} documents' });
  }
}

/** What went wrong with a file, and what to do about it. */
export function failureLabel(t: TFunction, reason: Failure): string {
  switch (reason) {
    case 'damaged':
      return t('md-fail-damaged', { ns: NS, defaultValue: 'The file is damaged or cut short.' });
    case 'encrypted':
      return t('md-fail-encrypted', { ns: NS, defaultValue: 'It is locked with a password. Save an unlocked copy first.' });
    case 'signed':
      return t('md-fail-signed', { ns: NS, defaultValue: 'It carries a digital signature, which any change would break.' });
    case 'layout':
      return t('md-fail-layout', { ns: NS, defaultValue: 'It is laid out in a way this editor cannot rewrite safely.' });
    case 'too-large':
      return t('md-fail-too-large', { ns: NS, defaultValue: 'The new tags do not fit in this format. Try a smaller cover or shorter text.' });
    case 'no-room':
      return t('md-fail-no-room', { ns: NS, defaultValue: 'It has no place for new metadata. Convert the picture to JPEG first.' });
    case 'archive':
      return t('md-fail-archive', { ns: NS, defaultValue: 'This archive cannot be unpacked here. Unpack it with another program and add its folder.' });
    case 'nothing':
      return t('md-fail-nothing', { ns: NS, defaultValue: 'There is nothing in it that can be edited here.' });
    case 'denied':
      return t('md-fail-denied', { ns: NS, defaultValue: 'The browser was not allowed to change it.' });
    case 'unknown':
      return t('md-fail-unknown', { ns: NS, defaultValue: 'Something went wrong. The original has not been changed.' });
  }
}

/** What a file is, on one line: "FLAC, 3:45, 912 kbps, 44.1 kHz". Units and format names are the same in every language. */
export function infoLine(info: FileInfo, size: string): string {
  const parts = [info.format];
  if (info.width && info.height) parts.push(`${info.width} × ${info.height}`);
  if (info.seconds) parts.push(formatClock(Math.round(info.seconds)));
  if (info.bitrate) parts.push(`${Math.round(info.bitrate / 1000)} kbps`);
  if (info.sampleRate) parts.push(`${Number((info.sampleRate / 1000).toFixed(1))} kHz`);
  if (info.exposure) parts.push(info.exposure);
  parts.push(size);
  return parts.join(' · ');
}
