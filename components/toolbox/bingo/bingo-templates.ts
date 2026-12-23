import type { TFunction } from 'i18next';
import { DEFAULT_SETUP, type BingoSetup } from '@/lib/toolbox/bingo';

export interface BingoTemplate {
  id: string;
  label: string;
  setup: Partial<BingoSetup>;
}

/** What a new set can start as: an empty word set, the two number games, and three filled lists. */
export function bingoTemplates(t: TFunction<'toolbox'>): BingoTemplate[] {
  return [
    { id: 'blank', label: t('bingo-new-blank', { defaultValue: 'Blank' }), setup: {} },
    { id: '75', label: t('bingo-kind-75', { defaultValue: '75-ball' }), setup: { kind: 'balls75', accent: '#1d4ed8' } },
    {
      id: '90',
      label: t('bingo-kind-90', { defaultValue: '90-ball' }),
      setup: { kind: 'balls90', accent: '#a21a4c', header: '' },
    },
    {
      id: 'trip',
      label: t('bingo-example-trip', { defaultValue: 'Road trip' }),
      setup: {
        accent: '#1c6b48',
        text: t('bingo-example-trip-list', {
          defaultValue:
            'Red car\nRoad works\nCow\nCaravan\nPolice car\nTunnel\nSomeone asks for food\nMotorbike\nBridge\nHorse\nTractor\nWrong turn\nAre we there yet?\nPetrol station\nAeroplane\nRiver\nDog in a car\nRainbow\nTraffic jam\nSinging along\nWindmill\nLorry with a face\nToilet stop\nSheep\nHot air balloon\nRoundabout\nYellow car\nCastle\nTrain\nSomeone falls asleep',
        }),
      },
    },
    {
      id: 'meeting',
      label: t('bingo-example-meeting', { defaultValue: 'Video meeting' }),
      setup: {
        accent: '#5b3fa0',
        text: t('bingo-example-meeting-list', {
          defaultValue:
            'You are on mute\nCan everyone see my screen?\nDog barks\nSorry, go ahead\nLet us circle back\nSomeone joins late\nChild walks in\nFrozen face\nCan you hear me?\nQuick win\nTake it offline\nWrong window shared\nTyping noises\nAwkward silence\nNext slide, please\nDoorbell rings\nHard stop at the hour\nWho just joined?\nEcho\nCamera off\nLow hanging fruit\nCoffee refill\nLet me share my screen\nI will follow up by email\nTwo people talk at once\nCat on the keyboard\nThis could be an email\nMy internet is slow\nAny other business?\nRunning five minutes over',
        }),
      },
    },
    {
      id: 'film',
      label: t('bingo-example-film', { defaultValue: 'Film night' }),
      setup: {
        accent: '#8a5a00',
        text: t('bingo-example-film-list', {
          defaultValue:
            'Car chase\nSlow motion\nSomeone says the title\nHero walks from an explosion\nPhone has no signal\nVillain explains the plan\nTraining montage\nFake name\nDramatic rain\nOne last job\nSplit up to search\nA mirror scare\nThe dog survives\nMaking a toast\nFlashback\nBreaking the fourth wall\nCountdown timer\nSomeone falls in water\nDisguise\nA map on the wall\nRooftop scene\nBroken glass\nA kiss\nSpit take\nSecret door\nSunset\nLast second rescue\nCameo\nSomeone faints\nSequel hint',
        }),
      },
    },
  ].map((template) => ({
    ...template,
    setup: { ...(template.id === 'blank' ? {} : { title: template.label }), ...template.setup } as Partial<BingoSetup>,
  }));
}

/** The set as its tile draws it: one fixed deal, the same on the server and in the browser. */
export const templateSetup = (template: BingoTemplate): BingoSetup => ({ ...DEFAULT_SETUP, ...template.setup });
