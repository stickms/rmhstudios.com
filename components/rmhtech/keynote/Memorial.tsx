/**
 * The opening of the index, in honour of Steve Jobs (1955–2011), set as Apple set its own tribute: a white page, his
 * portrait centred (Albert Watson's, hand to chin, used with permission), his name and years beneath it, nothing else
 * until the reader moves on. The portrait assembles from neurons on first sight (NeuronPortrait) and develops into the
 * photograph. Black and white only. The lab's own first screen follows it.
 *
 * The photograph is the content and paints with the server's HTML; with no script it develops by CSS alone (keynote.css,
 * `kn-develop`). Still path: the photograph at once, no canvas.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { NeuronPortrait } from './NeuronPortrait';
import { PHOTOS, photoImg, photoSrc } from './photos';
import './keynote.css';

export function Memorial() {
  const { t } = useTranslation('c-rmhtech');
  const [developed, setDeveloped] = useState(false);
  const img = photoImg('memorial');
  return (
    <section className="kn-memorial" aria-labelledby="kn-mem-name" data-developed={developed ? '' : undefined}>
      <figure className="kn-mem-portrait">
        <div className="kn-mem-frame">
          <img
            className="kn-mem-photo"
            {...img}
            sizes="(min-width: 640px) 520px, 86vw"
            alt={t('keynote.memorial.alt-2', {
              defaultValue:
                'Steve Jobs in black and white against white: round rimless glasses, a grey beard, a black turtleneck, his hand to his chin, looking straight at the camera.',
            })}
            fetchPriority="high"
            decoding="async"
          />
          <NeuronPortrait src={photoSrc(PHOTOS.memorial, 600)} onDeveloped={() => setDeveloped(true)} />
        </div>
        <figcaption className="kn-mem-credit">
          {t('keynote.memorial.credit', { defaultValue: 'Photograph: {{credit}}', credit: PHOTOS.memorial.credit })}
        </figcaption>
      </figure>
      <div className="kn-mem-text">
        <p className="kn-mem-kicker">{t('keynote.memorial.kicker', { defaultValue: 'In memoriam' })}</p>
        <h2 id="kn-mem-name" className="kn-mem-name">
          Steve Jobs
        </h2>
        <p className="kn-mem-years">
          <time dateTime="1955-02-24">1955</time>
          <span className="kn-mem-dash" aria-hidden="true" />
          <span className="ai-sr">{t('keynote.memorial.to', { defaultValue: 'to' })}</span>
          <time dateTime="2011-10-05">2011</time>
        </p>
        <blockquote className="kn-mem-quote">
          <p>{t('keynote.memorial.quote', { defaultValue: '“…it’s the equivalent of a bicycle for our minds.”' })}</p>
          <footer>
            <cite>
              {t('keynote.memorial.cite', { defaultValue: 'On the personal computer, Memory & Imagination, 1990' })}
            </cite>
          </footer>
        </blockquote>
        <p className="kn-mem-dedication">
          {t('keynote.memorial.dedication', {
            defaultValue:
              'He called the computer a bicycle for the mind. We are building one for the brain itself, and this lab is dedicated to his memory.',
          })}
        </p>
        <a className="kn-mem-cue" href="#ai-h1">
          {t('keynote.memorial.enter', { defaultValue: 'Enter the lab' })}
          <span className="kn-mem-cue-arrow" aria-hidden="true">
            ↓
          </span>
        </a>
      </div>
    </section>
  );
}
