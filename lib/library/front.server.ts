/**
 * The library's front page as one answer, for the Rust web server. Each part comes from the function the React
 * loader's server functions call (`app/routes/_site/library/index.tsx`), so the two pages show the same books.
 */
import { albumCount } from '@/lib/albums';
import { listAlbums } from '@/lib/albums.server';
import { getAllPosts, type Post } from '@/lib/blog';
import { listCollectionsView } from '@/lib/library/collections.server';
import { listAllBooks, listAllBooksForAdmin } from '@/lib/library/library.server';
import { listContinueReading } from '@/lib/library/reader-sync.server';
import { listPlaylists } from '@/lib/playlists.server';
import { getGoalProgress } from '@/lib/reading/shelves.server';

export async function loadLibraryFront(viewer: { id: string; isAdmin: boolean } | null) {
  const year = new Date().getUTCFullYear();
  const [books, posts, collections, albums, playlists, reading] = await Promise.all([
    // An admin manages the hidden ones too.
    viewer?.isAdmin ? listAllBooksForAdmin() : listAllBooks(),
    getAllPosts(['title', 'date', 'slug', 'description', 'tags']) as Promise<Partial<Post>[]>,
    listCollectionsView(viewer),
    listAlbums(),
    viewer ? listPlaylists(viewer.id) : null,
    viewer
      ? Promise.all([listContinueReading(viewer.id), getGoalProgress(viewer.id, year)]).then(([continued, goal]) => ({
          books: continued,
          goal,
          year,
        }))
      : null,
  ]);
  return {
    // The shelf's manual order, title as the tiebreak (the page's `byOrder`).
    books: books.sort((a, b) => (a.position ?? 0) - (b.position ?? 0) || a.title.localeCompare(b.title)),
    posts,
    collections,
    // A card shows a cover and two prints; the slides' words are only searched.
    albums: albums.map((album) => ({
      id: album.id,
      title: album.title,
      cover: album.cover,
      prints: album.slides.slice(1, 3).map((slide) => slide.thumb),
      words: [album.description, ...album.slides.map((slide) => slide.alt)].join(' '),
      ...albumCount(album),
    })),
    playlists,
    reading,
  };
}
