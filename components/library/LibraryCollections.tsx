/**
 * LibraryCollections — the "series / collections" area on the library page.
 *
 * Each collection is shown as a single book-like tile (with an AI-generated cover,
 * or a titled placeholder) rather than a full inline shelf — clicking a tile opens
 * a modal that reveals its member books. A signed-in reader can build their own:
 * create a series, add books they uploaded (admins: any book), reorder/remove,
 * rename, delete, and generate a cover. All mutations go through
 * /api/library/collection(s)* which enforce ownership; this component is controlled
 * by the page (which owns the collection list so the main shelf can hide books that
 * already live in a collection) and calls `onChanged` after each change.
 */
import { Cells } from '@/components/ui/rules';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { dealCollection, gatherCollection } from './collection-deal';
import { BookLeaves } from './BookLeaves';
import { ShelfCover } from './ShelfCover';
import { LibraryDialogShell } from './LibraryDialogShell';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { EmptyState } from '@/components/ui/empty-state';
import { Check, FolderPlus, ImagePlus, Layers, Loader2, Pencil, Plus, Trash2 } from 'lucide-react';
import type { LibraryBook } from '@/lib/library/library';
import type { CollectionView } from '@/lib/library/collections';
import { useReveal } from './LibraryReveal';
import { LibraryContextMenu, useContextMenu, type MenuItem } from './LibraryContextMenu';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { usePrompt } from '@/components/ui/prompt-dialog';
import { toast } from '@/lib/toast';
import '@/components/library/library.css';
import '@/components/rmhvibe/vibe.css';
import { api } from '@/lib/contract/client';
import {
  addLibraryCollectionBookApi,
  createLibraryCollectionApi,
  deleteLibraryCollectionApi,
  generateLibraryCollectionCoverApi,
  removeLibraryCollectionBookApi,
  updateLibraryCollectionApi,
} from '@/lib/library/collections.contract';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';

/** Cover image styled to fill the 3D book cover (absolute inset-0), with blur-up. */
const COVER_WRAP = 'absolute inset-0 z-0 h-full w-full rounded-[3px_6px_6px_3px]';
const COVER_IMG = 'h-full w-full object-top';

export function LibraryCollections({
  books,
  collections,
  onChanged,
  isAdmin,
  myHandle,
  canCreate,
  query = '',
}: {
  books: LibraryBook[];
  collections: CollectionView[];
  onChanged: () => void | Promise<void>;
  isAdmin: boolean;
  myHandle: string | null;
  canCreate: boolean;
  query?: string;
}) {
  const { t } = useTranslation('library');
  const refusalText = useRefusalText();
  const confirm = useConfirm();
  const prompt = usePrompt();
  const [creating, setCreating] = useState(false);
  const [addingTo, setAddingTo] = useState<CollectionView | null>(null);
  const [opened, setOpened] = useState<CollectionView | null>(null);
  // The opened collection's cover on the shelf: its volumes are dealt out of it and gathered back (collection-deal.ts).
  const openedFrom = useRef<HTMLElement | null>(null);
  const [generating, setGenerating] = useState<string | null>(null);

  // Hide empty collections from people who can't edit them; owners still see theirs.
  const q = query.trim().toLowerCase();
  const visible = collections
    .filter((c) => c.books.length > 0 || c.canEdit)
    .filter(
      (c) =>
        !q ||
        c.title.toLowerCase().includes(q) ||
        c.description.toLowerCase().includes(q) ||
        c.books.some((book) => book.title.toLowerCase().includes(q)),
    );

  async function createCollection(title: string, description: string) {
    const ok = await api(createLibraryCollectionApi, { body: { title, description } }).then(
      () => true,
      () => false,
    );
    setCreating(false);
    if (ok) {
      await onChanged();
    }
  }

  async function removeCollection(c: CollectionView) {
    if (
      !(await confirm({
        title: t('collection-delete-confirm', {
          defaultValue: 'Delete this collection? The books are not deleted.',
        }),
        danger: true,
      }))
    )
      return;
    const ok = await api(deleteLibraryCollectionApi, { params: { id: c.id } }).then(
      () => true,
      () => false,
    );
    if (ok) await onChanged();
  }

  async function renameCollection(c: CollectionView) {
    const title = await prompt({
      title: t('collection-rename-prompt', { defaultValue: 'Collection name' }),
      initialValue: c.title,
    });
    if (title === null) return;
    const ok = await api(updateLibraryCollectionApi, { params: { id: c.id }, body: { title } }).then(
      () => true,
      () => false,
    );
    if (ok) await onChanged();
  }

  async function addBook(c: CollectionView, slug: string) {
    const ok = await api(addLibraryCollectionBookApi, {
      params: { id: c.id },
      body: { bookSlug: slug },
    }).then(
      () => true,
      () => false,
    );
    if (ok) await onChanged();
  }

  async function removeBook(c: CollectionView, slug: string) {
    const ok = await api(removeLibraryCollectionBookApi, {
      params: { id: c.id },
      body: { bookSlug: slug },
    }).then(
      () => true,
      () => false,
    );
    if (ok) await onChanged();
  }

  async function generateCover(c: CollectionView) {
    setGenerating(c.id);
    let failure: unknown = null;
    const ok = await api(generateLibraryCollectionCoverApi, { params: { id: c.id } }).then(
      () => true,
      (e: unknown) => {
        failure = e;
        return false;
      },
    );
    setGenerating(null);
    if (ok) {
      await onChanged();
    } else {
      toast.error(
        refusalText.maybe(failure) ?? t('cover-failed', { defaultValue: 'Could not generate a cover.' }),
      );
    }
  }

  if (!q && visible.length === 0 && !canCreate) return null;

  // Show official/curated series first, then user-made ones below.
  const official = visible.filter((c) => c.official);
  const userMade = visible.filter((c) => !c.official);

  const renderGroup = (group: CollectionView[]) => (
    <Cells columns={3} className="lib-cells">
      {group.map((c) => (
        <CollectionTile
          key={c.id}
          collection={c}
          generating={generating === c.id}
          onOpen={(cover) => {
            openedFrom.current = cover;
            setOpened(c);
          }}
          onAdd={() => setAddingTo(c)}
          onRename={() => renameCollection(c)}
          onDelete={() => removeCollection(c)}
          onCover={() => generateCover(c)}
        />
      ))}
    </Cells>
  );

  // Live versions of the collections referenced by open modals (so edits reflect).
  const addingLive = addingTo ? (collections.find((c) => c.id === addingTo.id) ?? addingTo) : null;
  const openedLive = opened ? (collections.find((c) => c.id === opened.id) ?? opened) : null;

  return (
    <section className="lib__section lib-collections relative lib-section-shell rule-section">
      <div className="lib-collections__head">
        <h2 className="lib__section-title">
          {t('section-collections', { defaultValue: 'Collections' })}
        </h2>
        <div className="lib-collections__head-actions">
          {canCreate && (
            <button type="button" className="lib-upload__open rounded-full" onClick={() => setCreating(true)}>
              <FolderPlus size={14} aria-hidden="true" />
              <span className="lib-upload__open-label">
                {t('new-collection', { defaultValue: 'New collection' })}
              </span>
            </button>
          )}
        </div>
      </div>

      {visible.length === 0 ? (
        // The section's empty state, the same quiet form as the Playlists section's (sections-refresh.css).
        <EmptyState
          title={
            q
              ? t('no-collections-match', { defaultValue: 'No collections match that search.' })
              : t('collections-empty-title', { defaultValue: 'No collections yet' })
          }
          description={
            q ? undefined : t('collections-empty-desc', { defaultValue: 'Create one to group books into a series.' })
          }
        />
      ) : (
        <>
          {official.length > 0 && (
            <div className="lib-collections__group-wrap">
              {userMade.length > 0 && (
                <h3 className="lib-collections__subhead">
                  {t('collections-official', { defaultValue: 'Curated series' })}
                </h3>
              )}
              {renderGroup(official)}
            </div>
          )}
          {userMade.length > 0 && (
            <div className="lib-collections__group-wrap">
              <h3 className="lib-collections__subhead">
                {t('collections-community', { defaultValue: 'Reader collections' })}
              </h3>
              {renderGroup(userMade)}
            </div>
          )}
        </>
      )}

      {creating && <CreateModal onClose={() => setCreating(false)} onCreate={createCollection} />}
      {openedLive && <ViewModal collection={openedLive} from={openedFrom} onClose={() => setOpened(null)} />}
      {addingLive && (
        <AddBooksModal
          collection={addingLive}
          books={books}
          isAdmin={isAdmin}
          myHandle={myHandle}
          onAdd={(slug) => addBook(addingLive, slug)}
          onRemove={(slug) => removeBook(addingLive, slug)}
          onClose={() => setAddingTo(null)}
        />
      )}
    </section>
  );
}

/**
 * A single collection rendered as a book-like tile that opens to reveal its
 * books. Owners/admins right-click the tile for management actions (add books,
 * cover, rename, delete) — the same actions the old "Manage" toolbar exposed.
 */
function CollectionTile({
  collection: c,
  generating,
  onOpen,
  onAdd,
  onRename,
  onDelete,
  onCover,
  ...rest
}: {
  'data-last-row'?: string;
  collection: CollectionView;
  generating: boolean;
  onOpen: (cover: HTMLElement | null) => void;
  onAdd: () => void;
  onRename: () => void;
  onDelete: () => void;
  onCover: () => void;
}) {
  const { t } = useTranslation('library');
  const revealRef = useReveal();
  const menu = useContextMenu();
  const count = c.books.length;
  const countLabel = t('book-count', { count, defaultValue_one: '{{count}} book', defaultValue: '{{count}} books' });

  const items: MenuItem[] = [
    { type: 'label', label: c.title },
    {
      icon: <Plus size={15} />,
      label: t('add-books', { defaultValue: 'Add books' }),
      onSelect: onAdd,
    },
    {
      icon: <ImagePlus size={15} />,
      label: c.coverUrl
        ? t('regenerate-cover', { defaultValue: 'Regenerate cover' })
        : t('generate-cover', { defaultValue: 'Generate cover' }),
      onSelect: onCover,
      disabled: generating,
    },
    {
      icon: <Pencil size={15} />,
      label: t('rename', { defaultValue: 'Rename' }),
      onSelect: onRename,
    },
    { type: 'separator' },
    {
      icon: <Trash2 size={15} />,
      label: t('delete', { defaultValue: 'Delete' }),
      danger: true,
      onSelect: onDelete,
    },
  ];

  return (
    <li
      {...rest}
      ref={revealRef}
      className="lib-book__wrap lib-coll-tile lib-reveal"
      onContextMenu={c.canEdit ? menu.openAt : undefined}
    >
      <button
        type="button"
        className="lib-book lib-coll-tile__btn"
        onClick={(e) => onOpen(e.currentTarget.querySelector<HTMLElement>('.lib-book__cover'))}
        aria-label={t('open-collection', { title: c.title, defaultValue: 'Open {{title}}' })}
      >
        <div className="lib-book__3d">
          {/* Up to two more books fanned out behind the cover, so the collection reads as three. */}
          {c.books.slice(0, Math.min(2, Math.max(count - 1, 0))).map((b, i) => (
            <span
              key={b.slug}
              className={`lib-coll-tile__back lib-coll-tile__back--${i + 1}`}
              aria-hidden="true"
            >
              {b.coverUrl && (
                <ShelfCover
                  src={b.coverUrl}
                  alt=""
                  fit="cover"
                  width={150}
                  sizes="150px"
                  loading="eager"
                  className="absolute inset-0 h-full w-full rounded-[3px_6px_6px_3px]"
                  imgClassName="h-full w-full object-top"
                />
              )}
            </span>
          ))}
          <div className={`lib-book__cover ${c.coverUrl ? 'has-cover' : ''}`}>
            <span className="lib-book__edge" aria-hidden="true" />
            {c.coverUrl ? (
              <ShelfCover
                src={c.coverUrl}
                alt={c.title}
                fit="cover"
                width={150}
                sizes="150px"
                className={COVER_WRAP}
                imgClassName={COVER_IMG}
              />
            ) : (
              <span className="lib-book__title">{c.title}</span>
            )}
            <span className="lib-coll-tile__badge">
              <Layers size={12} aria-hidden="true" /> {count}
            </span>
            {!c.coverUrl && <span className="lib-book__mark">RMH</span>}
            {generating && (
              <span className="lib-coll-tile__gen" aria-hidden="true">
                <Loader2 className="lib-spin" size={22} />
              </span>
            )}
          </div>
        </div>
        <div className="lib-book__meta">
          <p className="lib-book__name">{c.title}</p>
          <p className="lib-book__by">{countLabel}</p>
        </div>
      </button>

      {c.canEdit && (
        <LibraryContextMenu
          pos={menu.pos}
          onClose={menu.close}
          items={items}
          label={t('manage', { defaultValue: 'Manage' })}
        />
      )}
    </li>
  );
}

/** Modal that reveals a collection's member books. */
function ViewModal({
  collection: c,
  from,
  onClose: close,
}: {
  collection: CollectionView;
  from: { current: HTMLElement | null };
  onClose: () => void;
}) {
  const { t } = useTranslation('library');
  const panelRef = useRef<HTMLDivElement | null>(null);
  // Dealt out of the stack on open, gathered back into it on close (collection-deal.ts); under Still, as before. The
  // panel is portalled and mounts a beat after this component, so the deal starts from its ref, before it paints.
  const dealt = useRef(false);
  const attach = useCallback(
    (el: HTMLDivElement | null) => {
      panelRef.current = el;
      if (el && !dealt.current) {
        dealt.current = true;
        dealCollection(el, from.current);
      }
    },
    [from],
  );
  const onClose = useCallback(() => {
    if (!panelRef.current || !gatherCollection(panelRef.current, from.current, close)) close();
  }, [from, close]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);

  const by =
    c.owner && (c.owner.handle || c.owner.name) && !c.official
      ? t('collection-by', {
          who: c.owner.handle ? `@${c.owner.handle}` : c.owner.name,
          defaultValue: 'by {{who}}',
        })
      : null;

  return (
    <LibraryDialogShell onClose={onClose}>
      <div ref={attach} className="surface-overlay lib-upload lib-coll-modal" onMouseDown={(e) => e.stopPropagation()}>
        <div className="lib-upload__head">
          <div className="lib-collections__group-titles">
            <h2 className="lib-upload__title">{c.title}</h2>
            {c.description && <p className="lib-collections__group-desc">{c.description}</p>}
            {by && <p className="lib-book__by">{by}</p>}
          </div>
          <button
            type="button"
            className="lib-upload__close"
            onClick={onClose}
            aria-label={t('close', { defaultValue: 'Close' })}
          >
            ×
          </button>
        </div>
        {c.books.length === 0 ? (
          <p className="vibe-hint lib-collections__empty">
            {t('collection-empty', { defaultValue: 'No books yet.' })}
          </p>
        ) : (
          <div className="lib__shelf lib-collections__shelf" role="list">
            {c.books.map((b) => (
              <div className="lib-book__wrap" role="listitem" key={`${c.id}-${b.slug}`}>
                <BookCard book={b} onNavigate={close} />
              </div>
            ))}
          </div>
        )}
      </div>
    </LibraryDialogShell>
  );
}

/** A compact, non-editable book card (link to the reader). */
function BookCard({ book, onNavigate }: { book: LibraryBook; onNavigate?: () => void }) { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('library');
  const style = { '--book-hue': String(book.hue) } as React.CSSProperties;
  return (
    <Link
      to="/library/$slug"
      params={{ slug: book.slug }}
      className="lib-book"
      style={style}
      onClick={onNavigate}
      aria-label={t('open-book', { title: book.title, defaultValue: 'Open {{title}}' })}
    >
      <div className="lib-book__3d">
        <div className={`lib-book__cover ${book.coverUrl ? 'has-cover' : ''}`}>
          <span className="lib-book__edge" aria-hidden="true" />
          <BookLeaves />
          {book.coverUrl ? (
            <ShelfCover
              src={book.coverUrl}
              alt={book.title}
              fit="cover"
              width={150}
              sizes="150px"
              loading="eager"
              className={COVER_WRAP}
              imgClassName={COVER_IMG}
            />
          ) : (
            <span className="lib-book__title">{book.title}</span>
          )}
          {book.pages > 0 && (
            <span className="lib-book__pages-badge">{fmt.number(book.pages)} pp</span>
          )}
          {!book.coverUrl && <span className="lib-book__mark">RMH</span>}
        </div>
      </div>
      <div className="lib-book__meta">
        <p className="lib-book__name">{book.title}</p>
      </div>
    </Link>
  );
}

/** Small modal to name + describe a new collection. */
function CreateModal({
  onClose,
  onCreate,
}: {
  onClose: () => void;
  onCreate: (title: string, description: string) => void;
}) {
  const { t } = useTranslation('library');
  const [title, setTitle] = useState('');
  const [description, setDescription] = useState('');
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);
  return (
    <LibraryDialogShell onClose={onClose}>
      <div
        className="surface-overlay lib-upload"
        onMouseDown={(e) => e.stopPropagation()}
        style={{ maxWidth: 440 }}
      >
        <div className="lib-upload__head">
          <h2 className="lib-upload__title">
            {t('new-collection', { defaultValue: 'New collection' })}
          </h2>
          <button
            type="button"
            className="lib-upload__close"
            onClick={onClose}
            aria-label={t('close', { defaultValue: 'Close' })}
          >
            ×
          </button>
        </div>
        <div className="lib-upload__fields">
          <label className="lib-upload__label">
            {t('label-title', { defaultValue: 'Title' })}
            <Input
       
       value={title}
       maxLength={120}
       autoFocus
       onChange={(e) => setTitle(e.target.value)}
       placeholder={t('collection-title-placeholder', {
        defaultValue: 'e.g. My reading list',
       })}
      />
          </label>
          <label className="lib-upload__label">
            {t('label-description', { defaultValue: 'Description' })}
            <Textarea
       
       value={description}
       maxLength={500}
       onChange={(e) => setDescription(e.target.value)}
       placeholder={t('collection-desc-placeholder', { defaultValue: 'Optional' })}
      />
          </label>
        </div>
        <div className="lib-upload__actions">
          <button type="button" className="lib-upload__btn" onClick={onClose}>
            {t('cancel', { defaultValue: 'Cancel' })}
          </button>
          <button
            type="button"
            className="lib-upload__btn lib-upload__btn--primary"
            onClick={() => onCreate(title.trim(), description.trim())}
            disabled={!title.trim()}
          >
            {t('create', { defaultValue: 'Create' })}
          </button>
        </div>
      </div>
    </LibraryDialogShell>
  );
}

/** Modal to add/remove books to a collection from the viewer's own books (all, for admins). */
function AddBooksModal({
  collection,
  books,
  isAdmin,
  myHandle,
  onAdd,
  onRemove,
  onClose,
}: {
  collection: CollectionView;
  books: LibraryBook[];
  isAdmin: boolean;
  myHandle: string | null;
  onAdd: (slug: string) => void;
  onRemove: (slug: string) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation('library');
  const [query, setQuery] = useState('');
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);

  const inCollection = useMemo(
    () => new Set(collection.books.map((b) => b.slug)),
    [collection.books],
  );
  // Candidates: your own uploads (matched by handle), or every book for admins.
  const candidates = useMemo(() => {
    const q = query.trim().toLowerCase();
    return books
      .filter((b) => isAdmin || (myHandle && b.uploadedBy?.handle === myHandle))
      .filter((b) => !q || b.title.toLowerCase().includes(q));
  }, [books, isAdmin, myHandle, query]);

  return (
    <LibraryDialogShell onClose={onClose}>
      <div className="surface-overlay lib-upload" onMouseDown={(e) => e.stopPropagation()}>
        <div className="lib-upload__head">
          <h2 className="lib-upload__title">
            {t('add-to-collection', { name: collection.title, defaultValue: 'Add to “{{name}}”' })}
          </h2>
          <button
            type="button"
            className="lib-upload__close"
            onClick={onClose}
            aria-label={t('close', { defaultValue: 'Close' })}
          >
            ×
          </button>
        </div>
        <Input aria-label={t('field-search-books', { defaultValue: 'Search your books' })}
     
     value={query}
     onChange={(e) => setQuery(e.target.value)}
     placeholder={t('search-your-books', { defaultValue: 'Search your books…' })}
    />
        <ul className="lib-collections__picker">
          {candidates.length === 0 ? (
            <li className="lib-collections__picker-empty">
              {t('no-books-to-add', { defaultValue: 'No books to add. Upload some first.' })}
            </li>
          ) : (
            candidates.map((b) => {
              const added = inCollection.has(b.slug);
              return (
                <li key={b.slug} className="lib-collections__picker-row">
                  <span className="lib-collections__picker-title">{b.title}</span>
                  <button
                    type="button"
                    className={`lib-collections__picker-btn${added ? ' is-added' : ''}`}
                    onClick={() => (added ? onRemove(b.slug) : onAdd(b.slug))}
                    aria-pressed={added}
                  >
                    {added ? (
                      <>
                        <Check size={14} /> {t('added', { defaultValue: 'Added' })}
                      </>
                    ) : (
                      <>
                        <Plus size={14} /> {t('add', { defaultValue: 'Add' })}
                      </>
                    )}
                  </button>
                </li>
              );
            })
          )}
        </ul>
        <div className="lib-upload__actions">
          <button
            type="button"
            className="lib-upload__btn lib-upload__btn--primary"
            onClick={onClose}
          >
            {t('done', { defaultValue: 'Done' })}
          </button>
        </div>
      </div>
    </LibraryDialogShell>
  );
}
