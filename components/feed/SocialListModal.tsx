import { useEffect, useRef, useState, useCallback } from'react';
import { useTranslation } from'react-i18next';
import { UserAvatar } from'@/components/ui/UserAvatar';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';
import { UserRowSkeletons } from '@/components/ui/skeletons/UserRowSkeleton';
import { Dialog, DialogContent, DialogTitle } from'@/components/ui/dialog';
import { Link } from'@tanstack/react-router';
import { useSession } from'@/components/Providers';
import { api } from '@/lib/contract/client';
import { notifyFollowChanged } from '@/lib/discovery/margin-query';
import { toggleFollowApi } from '@/lib/profile/follow.contract';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { PrivateListNotice } from './PrivateListNotice';
import { ManageFollowsLink } from '@/components/follows/ManageFollowsLink';

import { Handle } from '@/components/ui/handle';
interface SocialUser {
 id: string;
 name: string | null;
 username: string | null;
 handle: string | null;
 image: string | null;
 isFollowing: boolean;
 isOwnProfile: boolean;
}

interface SocialListModalProps {
 open: boolean;
 onClose: () => void;
 userId: string;
 type:'followers'|'following';
 /** Set on the member's own profile: shows a link to the follow manager. */
 canManage?: boolean;
 /** Whose lists these are, for the private notice. */
 ownerName?: string | null;
}

export function SocialListModal({ open, onClose, userId, type, canManage, ownerName }: SocialListModalProps) {
 const [users, setUsers] = useState<SocialUser[]>([]);
 const [cursor, setCursor] = useState<string | null>(null);
 const [hasMore, setHasMore] = useState(true);
 const [loading, setLoading] = useState(false);
 // The owner keeps this list private from the viewer (403 LIST_PRIVATE): a notice, never rows.
 const [isPrivate, setIsPrivate] = useState(false);
 const [followingInProgress, setFollowingInProgress] = useState<Set<string>>(new Set());
 const sentinelRef = useRef<HTMLDivElement>(null);
 const initialFetched = useRef(false);
 const fetchingRef = useRef(false);
 const { data: session } = useSession();
 // Steel M9: rows replace the spinner and fade in; the class stays, so each later page's rows fade as they mount.
 const arrival = useArrival(users.length > 0 || !loading);

 const { t } = useTranslation('feed');
 const title = type ==='followers'? t('followers', { defaultValue:'Followers'}) : t('following', { defaultValue:'Following'});
 const endpoint = `/api/profile/${encodeURIComponent(userId)}/${type}`;

 // Reset when type/userId changes or modal opens
 useEffect(() => {
 if (open) {
 setUsers([]);
 setCursor(null);
 setHasMore(true);
 setIsPrivate(false);
 initialFetched.current = false;
 fetchingRef.current = false;
 }
 }, [open, userId, type]);

 const fetchPage = useCallback(async (currentCursor: string | null) => {
 if (fetchingRef.current) return;
 fetchingRef.current = true;
 setLoading(true);
 try {
 const params = new URLSearchParams({ limit:'20'});
 if (currentCursor) params.set('cursor', currentCursor);
 const res = await fetch(`${endpoint}?${params}`);
 if (res.status === 403) {
 setIsPrivate(true);
 setHasMore(false);
 return;
 }
 if (!res.ok) return;
 const data = await res.json();
 setUsers((prev) => [...prev, ...data.users]);
 setCursor(data.nextCursor);
 setHasMore(data.hasMore);
 } catch (error) {
 console.error('Fetch social list error:', error);
 } finally {
 setLoading(false);
 fetchingRef.current = false;
 }
 }, [endpoint]);

 // Initial fetch
 useEffect(() => {
 if (open && !initialFetched.current && !loading) {
 initialFetched.current = true;
 fetchPage(null);
 }
 // eslint-disable-next-line react-hooks/exhaustive-deps
 }, [open]);

 // Infinite scroll
 const observerCallback = useCallback(
 (entries: IntersectionObserverEntry[]) => {
 if (entries[0].isIntersecting && hasMore && !loading) {
 fetchPage(cursor);
 }
 },
 [hasMore, loading, fetchPage, cursor]
 );

 useEffect(() => {
 const sentinel = sentinelRef.current;
 if (!sentinel || !open) return;
 const observer = new IntersectionObserver(observerCallback, { rootMargin:'200px'});
 observer.observe(sentinel);
 return () => observer.disconnect();
 }, [observerCallback, open]);

 const handleFollowToggle = async (targetUser: SocialUser) => {
 if (!session || followingInProgress.has(targetUser.id)) return;

 setFollowingInProgress((prev) => new Set(prev).add(targetUser.id));
 const wasFollowing = targetUser.isFollowing;

 setUsers((prev) =>
 prev.map((u) =>
 u.id === targetUser.id ? { ...u, isFollowing: !wasFollowing } : u
 )
 );

 try {
 // A non-2xx throws HttpError, so the catch below is the revert path.
 await api(toggleFollowApi, { params: { id: targetUser.id } });
 notifyFollowChanged();
 } catch {
 setUsers((prev) =>
 prev.map((u) =>
 u.id === targetUser.id ? { ...u, isFollowing: wasFollowing } : u
 )
 );
 } finally {
 setFollowingInProgress((prev) => {
 const next = new Set(prev);
 next.delete(targetUser.id);
 return next;
 });
 }
 };

 return (
 <Dialog open={open} onOpenChange={(o) => { if (!o) onClose(); }}>
 <DialogContent className="max-w-md p-0 gap-0 flex flex-col max-h-[80dvh] overflow-hidden">
 {/* Header */}
 <div className="flex items-center justify-between px-5 py-4 border-b border-site-border shrink-0">
 <DialogTitle className="font-semibold text-lg text-site-text">
 {title}
 </DialogTitle>
 {canManage && <ManageFollowsLink tab={type} onNavigate={onClose} />}
 </div>

 {/* List */}
 <div className="overflow-y-auto flex-1">
 {isPrivate && <PrivateListNotice ownerName={ownerName} className={arrival} />}

 {users.length === 0 && !loading && !isPrivate && (
 <div className={cn('flex flex-col items-center justify-center py-12 px-5 text-center', arrival)}>
 <p className="text-site-text font-medium mb-1">{t('no-list-yet', { defaultValue:'No {{title}} yet', title: title.toLowerCase() })}</p>
 <p className="text-sm text-site-text-muted">
 {type ==='followers'
 ? t('no-followers-description', { defaultValue:'Nobody is following this user yet.'})
 : t('no-following-description', { defaultValue:"This user isn't following anyone yet."})}
 </p>
 </div>
 )}

 {users.map((user) => (
 <div
 key={user.id}
 className={cn(
 'flex items-center gap-3 px-5 py-3 hover:bg-site-surface-hover transition-colors border-b border-site-border/50',
 arrival,
 )}
 >
 <Link
 to={`/u/${user.handle || user.id}`as string}
 onClick={onClose}
 className="flex items-center gap-3 flex-1 min-w-0"
 >
 <UserAvatar src={user.image ?? undefined} alt={user.name || t('user-alt', { defaultValue:'User'})} size={40} fallbackName={user.name ?? undefined} />
 <div className="min-w-0">
 <p className="font-semibold text-site-text text-sm truncate">
 {user.name || user.username || t('unknown-user', { defaultValue:'Unknown'})}
 </p>
 {user.handle && (
 <p className="text-xs text-site-text-muted truncate"><Handle handle={user.handle} /></p>
 )}
 </div>
 </Link>

 {session && !user.isOwnProfile && (
 <button
 onClick={() => handleFollowToggle(user)}
 disabled={followingInProgress.has(user.id)}
 className={`shrink-0 px-4 py-2 rounded-site-sm text-xs font-semibold transition-[color,background-color,border-color,scale] duration-site-fast active:scale-95 ${
 user.isFollowing
 ?'border border-site-border text-site-text hover:border-site-danger hover:text-site-danger hover:bg-site-danger/10'
 :'bg-site-accent text-site-bg hover:bg-site-accent-hover'
 }`}
 >
 {user.isFollowing ? t('following', { defaultValue:'Following'}) : t('follow', { defaultValue:'Follow'})}
 </button>
 )}
 </div>
 ))}

 {loading && (
 <>
 <LoadingStatus />
 {/* People rows at the rows' own size: a first page fills the dialog, a next page adds two. */}
 <UserRowSkeletons count={users.length === 0 ? 6 : 2} action={!!session} />
 </>
 )}

 <div ref={sentinelRef} className="h-1"/>
 </div>
 </DialogContent>
 </Dialog>
 );
}
