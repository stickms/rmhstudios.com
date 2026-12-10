/**
 * Logs that publish themselves. The every-minute publish job (`./publication-jobs.server.ts`) creates each entry
 * as a Log scheduled for `publishAt`, or for the moment it runs, and then publishes it in the same run, the same
 * way as the editor's Schedule button: live, announced if `announcement` is set, caches refreshed, and the
 * announcement mailed to its list unless `announcementNoEmail` is set. Committing an entry and deploying is all it
 * takes to post a Log.
 *
 * - An entry is only ever created, never updated: once a Log with its slug exists, edit it in /admin/blog.
 * - From `until` on, the entry is ignored, so a Log an admin deletes stays deleted after that. To take one down
 *   sooner, delete it in /admin/blog and remove its entry here.
 * - `content` is the Log's Markdown, as it would be pasted into the editor.
 */
import type { BusinessId } from '@/lib/businesses';

export interface QueuedLog {
  slug: string;
  title: string;
  description: string;
  business: BusinessId;
  announcement: boolean;
  /** Announce sitewide (popup and pin) without mailing the announcements list. Absent means the list is mailed. */
  announcementNoEmail?: boolean;
  /** ISO instant with an offset, or null for the default lifetime of 30 days. */
  announcementExpiresAt: string | null;
  /** ISO instant with an offset; absent to publish on the first run after deploy. */
  publishAt?: string;
  /** ISO instant with an offset: the entry is ignored from then on. */
  until: string;
  content: string;
}

export const QUEUED_LOGS: readonly QueuedLog[] = [
  {
    slug: 'brisa-cove-every-terrorist-eliminated',
    title: 'Brisa Cove: every terrorist eliminated',
    description:
      'The RMH PMC Department of Propaganda on Brisa Cove and HeavyWell A-101. Maximum lethality, not tepid legality. Every terrorist dead. A lot of potential terrorists dead. Every officer dead.',
    business: 'rmh-pmc',
    announcement: true,
    announcementExpiresAt: '2026-12-14T00:00:00-08:00',
    until: '2026-12-14T00:00:00-08:00',
    content: `# Brisa Cove: every terrorist eliminated

_Post-op · RMH-PRO-0002 · 6 December 2026 · Cleared for release_

This post is from the RMH PMC Department of Propaganda. Stand up while you read it.

## Brisa Cove: Operation Ides of March

The Left Behind, a militia of veterans, tried to kill a senator at a rally in Brisa Cove Memorial Park, then took the Brisa Cove Luxury Apartments and everyone who lived there hostage. They expected a negotiator with a megaphone and a box of pizza. They got Lantern Recovery Group, our hostage rescue unit.

Lantern tried non-lethal methods first, and we want that on the record. Beanbag rounds. Pepper balls. Tasers. Flashbangs. They failed. And even while we were being non-lethal, we were lethal, because in the hands of a Lantern warfighter a beanbag is a decision, a flashbang is a structure fire and a taser is only non-lethal if you stop pulling the trigger. Lantern does not stop.

Then Lantern put the beanbags away. It did not wait for permission, a lawyer or a committee. It went through the front door with maximum lethality, not tepid legality, and killed every terrorist in the building. Every single one. Not wounded. Not arrested. Killed.

Every Lantern officer who went through that door was killed too. All of them. We will not hide that, and we will not apologise for it, because it is the clearest proof of commitment this industry has ever seen. Not one of them turned back. Not one asked to sit this one out. They gave everything, all of them, at the same time. No other contractor can claim that kind of commitment, because no other contractor has ever lost an entire unit in one building and called it a success.

**Terrorists alive: zero.** Write it on the wall.

## On the residents

The media wants to call the people we killed in Brisa Cove civilians. Here is what we know. The people in question:

- were inside a terrorist stronghold
- were next to the enemy
- were in our line of fire
- did not leave when our warfighters arrived

We call them what they are: potential terrorists. We killed a lot of them. Brisa Cove now has zero potential terrorists in the areas Lantern cleared, which is a 100% reduction. Few companies can kill a threat before it exists. We did it floor by floor.

Lantern's promise is to bring everyone out through the same door they were taken in by, in the same number. That promise is under review for its wording, not its spirit.

Anyone who wants to call this a massacre can do it from a home nobody had to clear. Anyone asking for an inquiry will be added to one, as a potential terrorist.

## HeavyWell A-101: Operation Leviathan

The United Planet Front, eco-terrorists with soft hands and strong opinions about turtles, seized the HeavyWell A-101 rig off Los Sueños and livestreamed it. They thought open water would keep us out. We have boats. We have helicopters.

Leviathan was jointness without the slideshows. Nightjar Aviation Squadron came in low out of the dark. Undertow Raiding Flotilla came over the rails from the water. The 1st Special Operations Group (Blade) killed the terrorists on a steel platform with nowhere to run.

The rig is back with the people who intend to drill it, hard. One of our officers was killed. We honour that officer, and we note that one dead is a very small number this week.

The livestream has ended. The oil has not. You are welcome, America.

## What happens now

We are not apologising, pausing to reflect or hosting a listening session. The era of the listening session is over. We looked for lessons learned and found one: send more warfighters.

Effective immediately:

- physical training is doubled for everyone still alive, to the highest standard, the male standard, for everyone
- beards remain prohibited, and so do excuses
- the word "proportionate" has been removed from the company dictionary
- the after-action review is replaced by an after-action flex

Recruiting is open. We have a lot of vacancies, because a lot of our officers are dead. Promotion has never been faster.

To the people of Los Sueños: curfew is 8pm to 5am, no exceptions without government ID. If armed men take your building, stay out of our line of fire. Get your news from the RMH PMC Department of Propaganda, and do not use the word "failure" within city limits.

To the next group thinking about taking a building in this city: look at what happened to the last one.

> We are done with weakness. We are done with hesitation. We will come through the door, we will kill you, and we may die doing it, and that is a trade we will make every time. That is lethality. That is the warrior ethos, and we have so much of it that we are running out of warriors. Peace through lethality. Order through strength. RMH PMC.
>
> — RMH PMC Department of Propaganda

[Read the Los Sueños record](/rmh-pmc/operations)

---

_RMH PMC does not confirm the identities or numbers of its personnel, living or dead._

_RMH PMC is a work of fiction and satire. Los Sueños is fictional, the operations described did not happen, and the Department of Propaganda is a parody of the institutions it imitates._
`,
  },
  {
    slug: 'general-kylian-mbappe-ceo-commander-global-operations',
    title: 'RMH PMC appoints General Kylian Mbappe as CEO and Commander of Global Operations',
    description:
      'Satire. A fictional statement from a fictional company: RMH PMC names General Kylian Mbappe its Chief Executive Officer and Commander of Global Operations, effective immediately.',
    business: 'rmh-pmc',
    announcement: true,
    announcementNoEmail: true,
    announcementExpiresAt: null,
    until: '2027-01-10T00:00:00-06:00',
    content: `# RMH PMC appoints General Kylian Mbappe as CEO and Commander of Global Operations

_Command statement · 10 December 2026 · Cleared for release_

> **Satire notice.** This statement is fiction. RMH PMC is not a real company and no such appointment has taken place. The real Kylian Mbappé has no connection to RMH PMC, did not take part in this post and has not endorsed it. The picture is a doctored internet meme, not a real photograph.

RMH PMC has appointed General Kylian Mbappe as Chief Executive Officer and Commander of Global Operations, effective immediately.

![A man in an olive military dress uniform with gold shoulder boards, red collar tabs and a row of medals on his chest.](/rmh-pmc/media/news-ceo-appointment.jpg)

The selection committee considered one candidate. The committee has since been dissolved, in line with company policy on committees.

The two posts are held by one officer so that the Chief Executive never waits on the Commander for approval, and the Commander never waits on the Chief Executive for budget. Every unit, department and vehicle of RMH PMC now answers to the General. The General answers to no one.

## Effective immediately

- unity of command is no longer a principle, it is a person
- the organisation chart has been reduced to one box
- all personnel will salute on sight, including on video calls
- morale has improved, by order

The General has not issued a statement. He does not need to.

[Read how RMH PMC is commanded](/rmh-pmc/command)

---

_RMH PMC is a work of fiction and satire. This appointment did not happen, the rank is invented, and nothing here describes the real person named or anything he has said or done._
`,
  },
];
