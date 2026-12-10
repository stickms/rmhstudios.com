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
    title: 'General Kylian Mbappe appointed CEO and Commander of Global Operations',
    description:
      'Satire. The RMH PMC Department of Propaganda on the new Chief Executive Officer and Commander of Global Operations. One candidate. Four minutes. One box on the chart. Salute on sight.',
    business: 'rmh-pmc',
    announcement: true,
    announcementNoEmail: true,
    announcementExpiresAt: null,
    until: '2027-01-10T00:00:00-06:00',
    content: `# General Kylian Mbappe appointed CEO and Commander of Global Operations

_Directive · RMH-PRO-0006 · 10 December 2026 · Cleared for release by order of the General_

> **Satire notice.** This is fiction. RMH PMC is not a real company and no such appointment has taken place. The real Kylian Mbappé has no connection to RMH PMC, did not take part in this post and has not endorsed it. The picture is a doctored internet meme, not a real photograph.

This is the only accurate account of the appointment. Stand up while you read it.

## The bottom line

- **New command.** General Kylian Mbappe is Chief Executive Officer and Commander of Global Operations, effective immediately.
- **One man, two jobs.** The Chief Executive signs the cheques. The Commander picks the targets. They are now the same signature.
- **There was a search.** It considered one candidate. It took four minutes.
- **Global means global.** Los Sueños was the warm-up.
- **Nothing gets softer.** Everything gets faster.

## The search

Weak institutions hire a recruiter. They form a panel. They publish a job description with the word "stakeholder" in it and interview nine men named Greg.

We did not do that. The board met at 0800. One name was put forward. Nobody put forward a second name, and Internal Intelligence has a list of everyone who thought about it. By 0804 the General had the job. By 0805 the selection committee had been dissolved, in line with company policy on committees.

No résumé was requested. Look at the picture. That is the résumé.

## The picture

![A man in an olive military dress uniform with gold shoulder boards, red collar tabs and a row of medals on his chest.](/rmh-pmc/media/news-ceo-appointment.jpg)

Study it. That is not a man who schedules a listening session. That is not a man who has ever circled back.

Count the medals. We did. We will not tell you what they are for, because it is classified, and because nobody told us either. The uniform is not RMH PMC issue. Nobody at headquarters has asked where it came from. Nobody is going to.

## One man, two jobs

Other companies have a chief executive in a fleece vest who has never held a perimeter, and a commander who has to ask him for ammunition money. That is two men, one meeting and a week of delay. Meetings are where lethality goes to die.

At RMH PMC the man who approves the budget and the man who spends it on light machine guns are now the same man. Approval time is zero. The request is granted before it is made.

## Global Operations

Until today our operations were confined to Los Sueños. That was not a limit. That was a warm-up.

Global means the globe. All of it. We have looked at the map and found a great deal of it uncleared. RMH Capital and Arasaka have been informed. They asked what the General needs. The answer is more.

## Effective immediately

- all warriors salute the General on sight, and that includes video calls, photographs and this post
- the organisation chart has been reduced to one box
- physical training is doubled. It was doubled last week. It is doubled again
- the word "interim" has been removed from the company dictionary, where it joins "proportionate"
- beards remain prohibited
- morale has improved, by order

Some will ask what happened to the previous Commander. Internal Intelligence will be in touch with them.

## The General has no comment

The General has not issued a statement. He does not explain. He does not clarify. He does not hold a town hall. This post is the statement, and it is ours.

## To Los Sueños

Curfew is 8pm to 5am. It always was. Now it starts on time.

If you see the General, salute. If you do not see the General, salute anyway. Get your news from the RMH PMC Department of Propaganda, and do not use the word "nepotism" within city limits. It does not apply, and you cannot spell it.

One General. One box on the chart. Our posture is excellent.

Peace through lethality. Order through strength. RMH PMC.

— RMH PMC Department of Propaganda, by order of the General

[Read the statement on the new armoury](/rmh-pmc/newsroom/new-armoury-four-operations)

---

_RMH PMC does not confirm the identities, numbers or movements of its personnel, with the one exception in the headline._

_RMH PMC is a work of fiction and satire. Los Sueños is fictional, this appointment did not happen, the rank is invented, and nothing here describes the real person named or anything he has said or done. The Department of Propaganda is a parody of the institutions it imitates._
`,
  },
];
