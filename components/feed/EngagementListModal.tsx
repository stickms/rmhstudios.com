import { useEffect, useState } from'react';
import { useTranslation } from 'react-i18next';
import { Link } from'@tanstack/react-router';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';
import { UserRowSkeletons } from '@/components/ui/skeletons/UserRowSkeleton';
import { Dialog, DialogContent, DialogTitle } from'@/components/ui/dialog';
import { UserAvatar } from'./UserAvatar';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

import { Handle } from '@/components/ui/handle';
interface EngagementUser {
 id: string;
 name: string | null;
 username: string | null;
 handle: string | null;
 image: string | null;
}

interface EngagementListModalProps {
 open: boolean;
 onClose: () => void;
 postId: string;
 commentId?: string;
 type:'likes'|'reposts';
}

export function EngagementListModal({ open, onClose, postId, commentId, type }: EngagementListModalProps) {
 const { t } = useTranslation('feed');
 const [users, setUsers] = useState<EngagementUser[]>([]);
 // Starts loading: the dialog mounts open and its first frame is the wait, not "No likes yet".
 const [loading, setLoading] = useState(open);
 // Steel M9: the list replaces its skeleton rows.
 const arrival = useArrival(!loading);

 const title = type ==='likes'
 ? t('liked-by', { defaultValue: 'Liked by' })
 : t('rermharkd-by', { defaultValue: "reRMHark'd by" });
 const base = commentId
 ? `/api/rmharks/${postId}/comment/${commentId}`
 : `/api/rmharks/${postId}`;
 const endpoint = `${base}/${type ==='likes'?'like':'repost'}`;

 useEffect(() => {
 if (!open) return;
 setLoading(true);
 setUsers([]);
 fetch(endpoint)
 .then((res) => res.json())
 .then((data) => setUsers(data))
 .catch(console.error)
 .finally(() => setLoading(false));
 }, [open, endpoint]);

 return (
 <Dialog open={open} onOpenChange={(o) => { if (!o) onClose(); }}>
 <DialogContent className="max-w-md p-0 gap-0 flex flex-col max-h-[80dvh] overflow-hidden">
 <div className="flex items-center justify-between px-5 py-4 border-b border-site-border shrink-0">
 <DialogTitle className="font-semibold text-lg text-site-text">
 {title}
 </DialogTitle>
 </div>

 <div className="overflow-y-auto flex-1">
 {users.length === 0 && !loading && (
 <div className={cn('flex flex-col items-center justify-center py-12 px-5 text-center', arrival)}>
 <p className="text-site-text font-medium mb-1">
 {type ==='likes'
 ? t('no-likes-yet', { defaultValue: 'No likes yet' })
 : t('no-rermharks-yet', { defaultValue: 'No reRMHarks yet' })}
 </p>
 </div>
 )}

 {users.map((user) => (
 <Link
 key={user.id}
 to={`/u/${user.handle || user.id}`as string}
 onClick={onClose}
 className={cn(
 'flex items-center gap-3 px-5 py-3 hover:bg-site-surface-hover active:scale-[0.99] transition-[background-color,scale] duration-site-fast border-b border-site-border/50',
 arrival,
 )}
 >
 <UserAvatar user={user} linkToProfile={false} />
 <div className="min-w-0">
 <p className="font-semibold text-site-text text-sm truncate">
 {user.name || user.username || t('unknown-user', { defaultValue: 'Unknown' })}
 </p>
 {user.handle && (
 <p className="text-xs text-site-text-muted truncate"><Handle handle={user.handle} /></p>
 )}
 </div>
 </Link>
 ))}

 {loading && (
 <>
 <LoadingStatus />
 {/* People rows at the rows' own size: a first page fills the dialog, a next page adds two. */}
 <UserRowSkeletons count={users.length === 0 ? 6 : 2} />
 </>
 )}
 </div>
 </DialogContent>
 </Dialog>
 );
}
