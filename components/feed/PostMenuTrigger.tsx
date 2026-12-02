import { type ButtonHTMLAttributes } from 'react';
import { MoreHorizontal } from 'lucide-react';

import { FeedAction } from '@/components/ui/feed-action';

interface PostMenuTriggerProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children'> {
  /** The accessible name, and the hover title: "Post actions", "More options". */
  label: string;
  /** Whether the menu it opens is showing. */
  open: boolean;
}

/**
 * The three dots that open a post's or a reply's menu (owner, 2026-11-13: "add a 'three dots' menu to posts on the
 * main feed, and change 'more' to use those dots as well"). One trigger for the feed row, the post card, the post
 * page and a reply, so the four cannot drift apart.
 *
 * It is drawn as a 16px glyph in the action row's ink and keeps a 44px hit area through `.feed-action`'s `::after`
 * (feed.css), so it can sit on a line of text without making the line taller.
 */
export const PostMenuTrigger = function PostMenuTrigger({
  label,
  open,
  ref,
  ...props
}: PostMenuTriggerProps & { ref?: React.Ref<HTMLButtonElement> }) {
  return <FeedAction ref={ref} icon={MoreHorizontal} label={label} iconOnly aria-haspopup="menu" aria-expanded={open} {...props} />;
};
