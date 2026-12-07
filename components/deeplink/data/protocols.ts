/**
 * The six capabilities written as laboratory protocols: numbered steps (some marked critical), the equipment and inputs
 * they need, and a troubleshooting table. The prose of `capabilities.ts` (what it does, method, evaluation, limits)
 * stays as the protocol's overview, principle, anticipated results and limitations; this file adds the procedure.
 *
 * Nothing here is clinical: every step is something done to a design, a simulation, a dataset or a draft. The `when`
 * of a step says how often or at what point it happens, never a made-up duration.
 */
import { useTranslation } from 'react-i18next';
import type { CapabilityId } from '@/lib/deeplink/site';

export interface ProtocolStep {
  title: string;
  body: string;
  when: string;
  /** A step whose omission invalidates what follows. Shown with a glyph and the words "Critical step". */
  critical: boolean;
}

export interface Protocol {
  steps: ProtocolStep[];
  /** Inputs and tools, each with the one fact that matters about it. */
  equipment: { name: string; spec: string }[];
  /** Problem, possible cause, solution. */
  trouble: { problem: string; cause: string; fix: string }[];
}

export function useProtocols(): Record<CapabilityId, Protocol> {
  const { t } = useTranslation('c-deeplink');
  return {
    'decoder-design': {
      steps: [
        {
          title: t('proto.decoder-design.s1.title', { defaultValue: 'Describe the recording' }),
          body: t('proto.decoder-design.s1.body', {
            defaultValue: 'Write down channel count, bin width, signal type and the control task. Everything later is conditioned on this sheet.',
          }),
          when: t('proto.decoder-design.s1.when', { defaultValue: 'Once per study' }),
          critical: false,
        },
        {
          title: t('proto.decoder-design.s2.title', { defaultValue: 'Fix the session split' }),
          body: t('proto.decoder-design.s2.body', {
            defaultValue: 'Assign whole sessions to training and to testing. Bins from one session never sit on both sides.',
          }),
          when: t('proto.decoder-design.s2.when', { defaultValue: 'Before any fitting' }),
          critical: true,
        },
        {
          title: t('proto.decoder-design.s3.title', { defaultValue: 'Draft the shortlist' }),
          body: t('proto.decoder-design.s3.body', {
            defaultValue: 'Propose a Wiener filter, a Kalman filter, a ReFIT-trained Kalman filter, a recurrent network and a latent-dynamics model.',
          }),
          when: t('proto.decoder-design.s3.when', { defaultValue: 'Per candidate' }),
          critical: false,
        },
        {
          title: t('proto.decoder-design.s4.title', { defaultValue: 'State each model’s assumptions' }),
          body: t('proto.decoder-design.s4.body', {
            defaultValue: 'For every candidate, write the state and observation model, the data it needs and the failure it expects first.',
          }),
          when: t('proto.decoder-design.s4.when', { defaultValue: 'Per candidate' }),
          critical: false,
        },
        {
          title: t('proto.decoder-design.s5.title', { defaultValue: 'Fit and score on held-out sessions' }),
          body: t('proto.decoder-design.s5.body', {
            defaultValue: 'Fit every candidate on the same training sessions. Score R² on the held-out sessions, with an interval over sessions.',
          }),
          when: t('proto.decoder-design.s5.when', { defaultValue: 'Per held-out session' }),
          critical: true,
        },
        {
          title: t('proto.decoder-design.s6.title', { defaultValue: 'Rank by evidence, hand over' }),
          body: t('proto.decoder-design.s6.body', {
            defaultValue: 'Rank, recommend the simpler decoder when sessions are few, and pass the ranking to closed-loop simulation. A human signs off.',
          }),
          when: t('proto.decoder-design.s6.when', { defaultValue: 'After step 5' }),
          critical: false,
        },
      ],
      equipment: [
        { name: t('proto.decoder-design.e1.name', { defaultValue: 'Binned features' }), spec: t('proto.decoder-design.e1.spec', { defaultValue: 'threshold crossings, sorted units or band power' }) },
        { name: t('proto.decoder-design.e2.name', { defaultValue: 'Target variable' }), spec: t('proto.decoder-design.e2.spec', { defaultValue: 'behavioural or intended velocity' }) },
        { name: t('proto.decoder-design.e3.name', { defaultValue: 'Session boundaries' }), spec: t('proto.decoder-design.e3.spec', { defaultValue: 'one label per recording day' }) },
        { name: t('proto.decoder-design.e4.name', { defaultValue: 'Latency budget' }), spec: t('proto.decoder-design.e4.spec', { defaultValue: 'the control loop’s limit, in ms' }) },
      ],
      trouble: [
        {
          problem: t('proto.decoder-design.t1.problem', { defaultValue: 'The recurrent network wins offline and loses in simulation.' }),
          cause: t('proto.decoder-design.t1.cause', { defaultValue: 'Offline accuracy ignores feedback; the user corrects the decoder’s errors.' }),
          fix: t('proto.decoder-design.t1.fix', { defaultValue: 'Rank again in closed-loop simulation and report both orderings.' }),
        },
        {
          problem: t('proto.decoder-design.t2.problem', { defaultValue: 'Held-out R² is far below training R².' }),
          cause: t('proto.decoder-design.t2.cause', { defaultValue: 'Too few sessions for a large model, or neighbouring bins leaked across the split.' }),
          fix: t('proto.decoder-design.t2.fix', { defaultValue: 'Re-split by session; if sessions are few, recommend the simpler decoder.' }),
        },
        {
          problem: t('proto.decoder-design.t3.problem', { defaultValue: 'A leaderboard place is offered as a control result.' }),
          cause: t('proto.decoder-design.t3.cause', { defaultValue: 'Benchmarks measure what they measure, offline.' }),
          fix: t('proto.decoder-design.t3.fix', { defaultValue: 'Quote it as a benchmark score and keep it out of the ranking.' }),
        },
      ],
    },
    'calibration-drift': {
      steps: [
        {
          title: t('proto.calibration-drift.s1.title', { defaultValue: 'Fit once, on day 1' }),
          body: t('proto.calibration-drift.s1.body', {
            defaultValue: 'Fit the decoder on the first calibration block and keep a frozen copy. It is the baseline every later day is scored against.',
          }),
          when: t('proto.calibration-drift.s1.when', { defaultValue: 'Day 1' }),
          critical: true,
        },
        {
          title: t('proto.calibration-drift.s2.title', { defaultValue: 'Track feature statistics' }),
          body: t('proto.calibration-drift.s2.body', {
            defaultValue: 'Compare each channel’s incoming statistics with the calibration set, session by session.',
          }),
          when: t('proto.calibration-drift.s2.when', { defaultValue: 'Every session' }),
          critical: false,
        },
        {
          title: t('proto.calibration-drift.s3.title', { defaultValue: 'Decide when to recalibrate' }),
          body: t('proto.calibration-drift.s3.body', {
            defaultValue: 'Recalibrate when the statistics diverge or decoder outputs degrade, not when the calendar says so.',
          }),
          when: t('proto.calibration-drift.s3.when', { defaultValue: 'When the data say so' }),
          critical: true,
        },
        {
          title: t('proto.calibration-drift.s4.title', { defaultValue: 'Choose the response' }),
          body: t('proto.calibration-drift.s4.body', {
            defaultValue: 'Compare a fresh calibration block, closed-loop batch adaptation, stabilisation to the day-1 latent space, and self-calibration from task outcomes.',
          }),
          when: t('proto.calibration-drift.s4.when', { defaultValue: 'Per drift event' }),
          critical: false,
        },
        {
          title: t('proto.calibration-drift.s5.title', { defaultValue: 'Score against the user’s time' }),
          body: t('proto.calibration-drift.s5.body', {
            defaultValue: 'Report performance on later days against the minutes each calibration cost, with intervals across days and users.',
          }),
          when: t('proto.calibration-drift.s5.when', { defaultValue: 'Every later day' }),
          critical: false,
        },
      ],
      equipment: [
        { name: t('proto.calibration-drift.e1.name', { defaultValue: 'Feature statistics' }), spec: t('proto.calibration-drift.e1.spec', { defaultValue: 'per channel and session' }) },
        { name: t('proto.calibration-drift.e2.name', { defaultValue: 'Decoder outputs' }), spec: t('proto.calibration-drift.e2.spec', { defaultValue: 'and task outcomes' }) },
        { name: t('proto.calibration-drift.e3.name', { defaultValue: 'Calibration log' }), spec: t('proto.calibration-drift.e3.spec', { defaultValue: 'the time each calibration cost' }) },
      ],
      trouble: [
        {
          problem: t('proto.calibration-drift.t1.problem', { defaultValue: 'The method wins on the day it was tuned and nowhere else.' }),
          cause: t('proto.calibration-drift.t1.cause', { defaultValue: 'Its settings were chosen on the days it is scored on.' }),
          fix: t('proto.calibration-drift.t1.fix', { defaultValue: 'Choose settings on earlier days and score on later ones.' }),
        },
        {
          problem: t('proto.calibration-drift.t2.problem', { defaultValue: 'Performance oscillates after adaptation is switched on.' }),
          cause: t('proto.calibration-drift.t2.cause', { defaultValue: 'The adaptive decoder and the adapting user are chasing each other.' }),
          fix: t('proto.calibration-drift.t2.fix', { defaultValue: 'Lower the batch learning rate and report the joint system as unstable.' }),
        },
        {
          problem: t('proto.calibration-drift.t3.problem', { defaultValue: 'Simulated drift is smaller than a real lab sees.' }),
          cause: t('proto.calibration-drift.t3.cause', { defaultValue: 'The drift model is an assumption, not a measurement.' }),
          fix: t('proto.calibration-drift.t3.fix', { defaultValue: 'State the drift that was simulated; fit it to the lab’s recordings before believing the answer.' }),
        },
      ],
    },
    'closed-loop-simulation': {
      steps: [
        {
          title: t('proto.closed-loop-simulation.s1.title', { defaultValue: 'Choose the encoding model' }),
          body: t('proto.closed-loop-simulation.s1.body', {
            defaultValue: 'Fit it to real data, or choose it for the study and say which. It decides what the simulated population does.',
          }),
          when: t('proto.closed-loop-simulation.s1.when', { defaultValue: 'Once per study' }),
          critical: false,
        },
        {
          title: t('proto.closed-loop-simulation.s2.title', { defaultValue: 'Build the user as a controller' }),
          body: t('proto.closed-loop-simulation.s2.body', {
            defaultValue: 'Give the user sensory delay and motor noise. Their intention drives the simulated population.',
          }),
          when: t('proto.closed-loop-simulation.s2.when', { defaultValue: 'Once per study' }),
          critical: false,
        },
        {
          title: t('proto.closed-loop-simulation.s3.title', { defaultValue: 'Set the task geometry' }),
          body: t('proto.closed-loop-simulation.s3.body', {
            defaultValue: 'Centre-out reaching, or a grid of keys. Fix target distances and widths before the first run.',
          }),
          when: t('proto.closed-loop-simulation.s3.when', { defaultValue: 'Before the first run' }),
          critical: false,
        },
        {
          title: t('proto.closed-loop-simulation.s4.title', { defaultValue: 'Validate against a known ordering' }),
          body: t('proto.closed-loop-simulation.s4.body', {
            defaultValue: 'Make the simulator reproduce a decoder ordering already seen in real closed-loop experiments. If it cannot, stop here.',
          }),
          when: t('proto.closed-loop-simulation.s4.when', { defaultValue: 'Before any prediction' }),
          critical: true,
        },
        {
          title: t('proto.closed-loop-simulation.s5.title', { defaultValue: 'Close the loop' }),
          body: t('proto.closed-loop-simulation.s5.body', {
            defaultValue: 'Run each candidate decoder with the simulated user watching the cursor and correcting it.',
          }),
          when: t('proto.closed-loop-simulation.s5.when', { defaultValue: 'Per decoder' }),
          critical: false,
        },
        {
          title: t('proto.closed-loop-simulation.s6.title', { defaultValue: 'Measure throughput' }),
          body: t('proto.closed-loop-simulation.s6.body', {
            defaultValue: 'Fitts’ index of difficulty for pointing, Wolpaw’s information transfer rate for discrete choices, with path efficiency beside both.',
          }),
          when: t('proto.closed-loop-simulation.s6.when', { defaultValue: 'Per run' }),
          critical: false,
        },
        {
          title: t('proto.closed-loop-simulation.s7.title', { defaultValue: 'Report the failure modes' }),
          body: t('proto.closed-loop-simulation.s7.body', {
            defaultValue: 'List where each decoder broke, and report the validation of step 4 with every result.',
          }),
          when: t('proto.closed-loop-simulation.s7.when', { defaultValue: 'With every result' }),
          critical: true,
        },
      ],
      equipment: [
        { name: t('proto.closed-loop-simulation.e1.name', { defaultValue: 'A decoder' }), spec: t('proto.closed-loop-simulation.e1.spec', { defaultValue: 'from decoder design' }) },
        { name: t('proto.closed-loop-simulation.e2.name', { defaultValue: 'Encoding model' }), spec: t('proto.closed-loop-simulation.e2.spec', { defaultValue: 'fitted, or chosen and named' }) },
        { name: t('proto.closed-loop-simulation.e3.name', { defaultValue: 'User model' }), spec: t('proto.closed-loop-simulation.e3.spec', { defaultValue: 'delay and noise stated' }) },
        { name: t('proto.closed-loop-simulation.e4.name', { defaultValue: 'Task geometry' }), spec: t('proto.closed-loop-simulation.e4.spec', { defaultValue: 'distances and widths' }) },
      ],
      trouble: [
        {
          problem: t('proto.closed-loop-simulation.t1.problem', { defaultValue: 'The simulator ranks decoders opposite to the real experiment.' }),
          cause: t('proto.closed-loop-simulation.t1.cause', { defaultValue: 'The user model corrects errors too well, or too slowly.' }),
          fix: t('proto.closed-loop-simulation.t1.fix', { defaultValue: 'Refit delay and noise to the real data. Without a match, do not use it to predict.' }),
        },
        {
          problem: t('proto.closed-loop-simulation.t2.problem', { defaultValue: 'Bits per minute look too high.' }),
          cause: t('proto.closed-loop-simulation.t2.cause', { defaultValue: 'Pauses between selections were left out of the timing.' }),
          fix: t('proto.closed-loop-simulation.t2.fix', { defaultValue: 'Recompute the rate with the time really spent per selection.' }),
        },
        {
          problem: t('proto.closed-loop-simulation.t3.problem', { defaultValue: 'Results carry a quirk of one dataset.' }),
          cause: t('proto.closed-loop-simulation.t3.cause', { defaultValue: 'The encoding model was fitted to that dataset alone.' }),
          fix: t('proto.closed-loop-simulation.t3.fix', { defaultValue: 'Repeat with an encoding model from a second dataset.' }),
        },
      ],
    },
    'signal-quality': {
      steps: [
        {
          title: t('proto.signal-quality.s1.title', { defaultValue: 'Read the specification' }),
          body: t('proto.signal-quality.s1.body', {
            defaultValue: 'Note sampling rate, filter corners, converter resolution and electrode impedances.',
          }),
          when: t('proto.signal-quality.s1.when', { defaultValue: 'Once per setup' }),
          critical: false,
        },
        {
          title: t('proto.signal-quality.s2.title', { defaultValue: 'Check the Nyquist limit' }),
          body: t('proto.signal-quality.s2.body', {
            defaultValue: 'The sampling rate must exceed twice the highest frequency of interest, with the anti-alias filter in front of the converter.',
          }),
          when: t('proto.signal-quality.s2.when', { defaultValue: 'Before recording' }),
          critical: true,
        },
        {
          title: t('proto.signal-quality.s3.title', { defaultValue: 'Compute the thermal floor' }),
          body: t('proto.signal-quality.s3.body', {
            defaultValue: 'From each impedance and the bandwidth, the Johnson–Nyquist noise no amplifier can beat.',
          }),
          when: t('proto.signal-quality.s3.when', { defaultValue: 'Per channel' }),
          critical: false,
        },
        {
          title: t('proto.signal-quality.s4.title', { defaultValue: 'Estimate noise robustly' }),
          body: t('proto.signal-quality.s4.body', {
            defaultValue: 'Use median(|x|) / 0.6745 on the raw trace. The spikes themselves do not inflate it.',
          }),
          when: t('proto.signal-quality.s4.when', { defaultValue: 'Per channel' }),
          critical: true,
        },
        {
          title: t('proto.signal-quality.s5.title', { defaultValue: 'Compare measured with floor' }),
          body: t('proto.signal-quality.s5.body', {
            defaultValue: 'A channel far above its thermal floor has a fault or interference. Say which, if the data allow.',
          }),
          when: t('proto.signal-quality.s5.when', { defaultValue: 'Per channel' }),
          critical: false,
        },
        {
          title: t('proto.signal-quality.s6.title', { defaultValue: 'Test the common average reference' }),
          body: t('proto.signal-quality.s6.body', {
            defaultValue: 'Re-reference to the array average and see whether shared noise falls.',
          }),
          when: t('proto.signal-quality.s6.when', { defaultValue: 'Once per array' }),
          critical: false,
        },
        {
          title: t('proto.signal-quality.s7.title', { defaultValue: 'Set the detection threshold' }),
          body: t('proto.signal-quality.s7.body', {
            defaultValue: 'A multiple of the robust noise estimate, then count detections and false positives on injected spikes.',
          }),
          when: t('proto.signal-quality.s7.when', { defaultValue: 'Per channel' }),
          critical: false,
        },
        {
          title: t('proto.signal-quality.s8.title', { defaultValue: 'Flag, and state what was checked' }),
          body: t('proto.signal-quality.s8.body', {
            defaultValue: 'Mark channels whose statistics look like artefact. Write down for how long each was observed.',
          }),
          when: t('proto.signal-quality.s8.when', { defaultValue: 'With every audit' }),
          critical: true,
        },
      ],
      equipment: [
        { name: t('proto.signal-quality.e1.name', { defaultValue: 'Acquisition settings' }), spec: t('proto.signal-quality.e1.spec', { defaultValue: 'rate, filters, bits' }) },
        { name: t('proto.signal-quality.e2.name', { defaultValue: 'Electrode impedances' }), spec: t('proto.signal-quality.e2.spec', { defaultValue: 'one per channel' }) },
        { name: t('proto.signal-quality.e3.name', { defaultValue: 'Raw data' }), spec: t('proto.signal-quality.e3.spec', { defaultValue: 'a few minutes per channel' }) },
      ],
      trouble: [
        {
          problem: t('proto.signal-quality.t1.problem', { defaultValue: 'A tone shows up at a frequency nobody applied.' }),
          cause: t('proto.signal-quality.t1.cause', { defaultValue: 'Undersampling folded it down: it is an alias.' }),
          fix: t('proto.signal-quality.t1.fix', { defaultValue: 'Raise the sampling rate or add the anti-alias filter, then record again.' }),
        },
        {
          problem: t('proto.signal-quality.t2.problem', { defaultValue: 'The threshold fires on everything.' }),
          cause: t('proto.signal-quality.t2.cause', { defaultValue: 'Noise was estimated as the standard deviation, which spikes inflate, or a channel is faulty.' }),
          fix: t('proto.signal-quality.t2.fix', { defaultValue: 'Use the median estimate; inspect the channel against its thermal floor.' }),
        },
        {
          problem: t('proto.signal-quality.t3.problem', { defaultValue: 'Two spike sorters disagree.' }),
          cause: t('proto.signal-quality.t3.cause', { defaultValue: 'In vivo there is no ground truth to settle it.' }),
          fix: t('proto.signal-quality.t3.fix', { defaultValue: 'Report the disagreement. Agreement between sorters is not correctness.' }),
        },
      ],
    },
    'dataset-audit': {
      steps: [
        {
          title: t('proto.dataset-audit.s1.title', { defaultValue: 'Trace every number' }),
          body: t('proto.dataset-audit.s1.body', {
            defaultValue: 'Follow each reported result back through the code to the data it used.',
          }),
          when: t('proto.dataset-audit.s1.when', { defaultValue: 'Per reported number' }),
          critical: false,
        },
        {
          title: t('proto.dataset-audit.s2.title', { defaultValue: 'Read the split definitions' }),
          body: t('proto.dataset-audit.s2.body', {
            defaultValue: 'Splits must follow sessions or blocks. Adjacent time bins on both sides leak through autocorrelation.',
          }),
          when: t('proto.dataset-audit.s2.when', { defaultValue: 'Once per analysis' }),
          critical: true,
        },
        {
          title: t('proto.dataset-audit.s3.title', { defaultValue: 'Test for circularity' }),
          body: t('proto.dataset-audit.s3.body', {
            defaultValue: 'Check that no feature, hyperparameter or reporting choice was made with the test data.',
          }),
          when: t('proto.dataset-audit.s3.when', { defaultValue: 'Per selection step' }),
          critical: true,
        },
        {
          title: t('proto.dataset-audit.s4.title', { defaultValue: 'Recompute chance' }),
          body: t('proto.dataset-audit.s4.body', {
            defaultValue: 'For the real number of test trials and classes, the accuracy a random classifier reaches by luck at p = 0.05.',
          }),
          when: t('proto.dataset-audit.s4.when', { defaultValue: 'Per result' }),
          critical: false,
        },
        {
          title: t('proto.dataset-audit.s5.title', { defaultValue: 'Recompute the transfer rate' }),
          body: t('proto.dataset-audit.s5.body', {
            defaultValue: 'Use the timing that was really used, pauses included, and list the assumptions of the Wolpaw formula.',
          }),
          when: t('proto.dataset-audit.s5.when', { defaultValue: 'Per result' }),
          critical: false,
        },
        {
          title: t('proto.dataset-audit.s6.title', { defaultValue: 'Check the datasheet' }),
          body: t('proto.dataset-audit.s6.body', {
            defaultValue: 'The dataset should ship with one: who recorded it, how, and what it is not for.',
          }),
          when: t('proto.dataset-audit.s6.when', { defaultValue: 'Once per dataset' }),
          critical: false,
        },
        {
          title: t('proto.dataset-audit.s7.title', { defaultValue: 'Issue the findings' }),
          body: t('proto.dataset-audit.s7.body', {
            defaultValue: 'Say which results are fragile and why. Do not say any result is true.',
          }),
          when: t('proto.dataset-audit.s7.when', { defaultValue: 'With every audit' }),
          critical: true,
        },
      ],
      equipment: [
        { name: t('proto.dataset-audit.e1.name', { defaultValue: 'Analysis code' }), spec: t('proto.dataset-audit.e1.spec', { defaultValue: 'as run, not as described' }) },
        { name: t('proto.dataset-audit.e2.name', { defaultValue: 'Split definitions' }), spec: t('proto.dataset-audit.e2.spec', { defaultValue: 'sessions and blocks' }) },
        { name: t('proto.dataset-audit.e3.name', { defaultValue: 'Trial metadata' }), spec: t('proto.dataset-audit.e3.spec', { defaultValue: 'timing, pauses, classes' }) },
        { name: t('proto.dataset-audit.e4.name', { defaultValue: 'Reported results' }), spec: t('proto.dataset-audit.e4.spec', { defaultValue: 'every headline metric' }) },
      ],
      trouble: [
        {
          problem: t('proto.dataset-audit.t1.problem', { defaultValue: 'Accuracy is 62% on 40 test trials and the paper calls it significant.' }),
          cause: t('proto.dataset-audit.t1.cause', { defaultValue: 'It was compared with 50%, which is too low a bar for a finite test set.' }),
          fix: t('proto.dataset-audit.t1.fix', { defaultValue: 'Compare with the chance threshold for 40 trials, and give the interval.' }),
        },
        {
          problem: t('proto.dataset-audit.t2.problem', { defaultValue: 'Accuracy drops when the split is redone by session.' }),
          cause: t('proto.dataset-audit.t2.cause', { defaultValue: 'Neighbouring bins had leaked across the first split.' }),
          fix: t('proto.dataset-audit.t2.fix', { defaultValue: 'Report the session-split number. The first one was not a test.' }),
        },
        {
          problem: t('proto.dataset-audit.t3.problem', { defaultValue: 'The audit finds nothing.' }),
          cause: t('proto.dataset-audit.t3.cause', { defaultValue: 'Choices made before data collection were never written down, so the audit cannot see them.' }),
          fix: t('proto.dataset-audit.t3.fix', { defaultValue: 'Say so. A clean audit shows no fragility found, not that the result is true.' }),
        },
      ],
    },
    'write-up': {
      steps: [
        {
          title: t('proto.write-up.s1.title', { defaultValue: 'Start from the registered protocol' }),
          body: t('proto.write-up.s1.body', {
            defaultValue: 'Write the methods from what was actually run, with the deviations log open beside it.',
          }),
          when: t('proto.write-up.s1.when', { defaultValue: 'Before any result' }),
          critical: true,
        },
        {
          title: t('proto.write-up.s2.title', { defaultValue: 'Report every planned comparison' }),
          body: t('proto.write-up.s2.body', {
            defaultValue: 'The null results go in as prominently as the wins. Keep exploratory results in a section of their own.',
          }),
          when: t('proto.write-up.s2.when', { defaultValue: 'Per comparison' }),
          critical: true,
        },
        {
          title: t('proto.write-up.s3.title', { defaultValue: 'Attach an interval' }),
          body: t('proto.write-up.s3.body', {
            defaultValue: 'Wilson for accuracies. t or bootstrap for means, over the unit that was replicated: sessions, not bins.',
          }),
          when: t('proto.write-up.s3.when', { defaultValue: 'Per estimate' }),
          critical: false,
        },
        {
          title: t('proto.write-up.s4.title', { defaultValue: 'Describe the decoder and the dataset' }),
          body: t('proto.write-up.s4.body', {
            defaultValue: 'A model card for each decoder, a datasheet for each dataset.',
          }),
          when: t('proto.write-up.s4.when', { defaultValue: 'Per decoder and dataset' }),
          critical: false,
        },
        {
          title: t('proto.write-up.s5.title', { defaultValue: 'Check number by number' }),
          body: t('proto.write-up.s5.body', {
            defaultValue: 'Every figure in the draft is matched to the analysis output. One that cannot be traced rejects the draft. A human author then edits and signs.',
          }),
          when: t('proto.write-up.s5.when', { defaultValue: 'Before it leaves' }),
          critical: true,
        },
      ],
      equipment: [
        { name: t('proto.write-up.e1.name', { defaultValue: 'Registered protocol' }), spec: t('proto.write-up.e1.spec', { defaultValue: 'frozen before the data' }) },
        { name: t('proto.write-up.e2.name', { defaultValue: 'Analysis outputs' }), spec: t('proto.write-up.e2.spec', { defaultValue: 'every number, with its source' }) },
        { name: t('proto.write-up.e3.name', { defaultValue: 'Audit report' }), spec: t('proto.write-up.e3.spec', { defaultValue: 'and the deviations log' }) },
      ],
      trouble: [
        {
          problem: t('proto.write-up.t1.problem', { defaultValue: 'A sentence in the draft reads well and has no source.' }),
          cause: t('proto.write-up.t1.cause', { defaultValue: 'A language model can write fluent text that is wrong.' }),
          fix: t('proto.write-up.t1.fix', { defaultValue: 'Delete it. A claim with no source is not corrected by hand.' }),
        },
        {
          problem: t('proto.write-up.t2.problem', { defaultValue: 'An interval looks too narrow.' }),
          cause: t('proto.write-up.t2.cause', { defaultValue: 'It was computed over bins, not over the sessions that were replicated.' }),
          fix: t('proto.write-up.t2.fix', { defaultValue: 'Recompute over sessions.' }),
        },
        {
          problem: t('proto.write-up.t3.problem', { defaultValue: 'A reader asks about a choice the paper never mentions.' }),
          cause: t('proto.write-up.t3.cause', { defaultValue: 'The protocol did not record it, so no interval can include it.' }),
          fix: t('proto.write-up.t3.fix', { defaultValue: 'Say it was unrecorded, and that the interval does not cover it.' }),
        },
      ],
    },
  };
}
