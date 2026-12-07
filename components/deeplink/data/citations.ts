/**
 * The literature RMH Deeplink cites. Every entry is a real, published work; RMH Deeplink itself is fictional. Titles,
 * authors and venues are bibliographic data, not interface copy, so they are not translated; the annotations are
 * (components/deeplink/data/annotations.tsx).
 *
 * `authors` is the short form ("Gilja V, Nuyujukian P, … Shenoy KV" is written as the first author plus "et al." when
 * there are more than three). Volume and pages are given where we are sure of them and left out where we are not.
 */

export type Topic = 'foundations' | 'acquisition' | 'decoding' | 'closed-loop' | 'evaluation' | 'regions' | 'ethics';

export interface Citation {
  id: string;
  authors: string;
  year: number;
  title: string;
  venue: string;
  /** Volume, issue and pages, as printed. */
  where?: string;
  topic: Topic;
}

export const CITATIONS = [
  // ── foundations ──
  { id: 'shannon1948', authors: 'Shannon CE', year: 1948, title: 'A mathematical theory of communication', venue: 'Bell System Technical Journal', where: '27:379–423, 623–656', topic: 'foundations' },
  { id: 'shannon1949', authors: 'Shannon CE', year: 1949, title: 'Communication in the presence of noise', venue: 'Proceedings of the IRE', where: '37(1):10–21', topic: 'foundations' },
  { id: 'kalman1960', authors: 'Kalman RE', year: 1960, title: 'A new approach to linear filtering and prediction problems', venue: 'Journal of Basic Engineering', where: '82(1):35–45', topic: 'foundations' },
  { id: 'georgopoulos1986', authors: 'Georgopoulos AP, Schwartz AB, Kettner RE', year: 1986, title: 'Neuronal population coding of movement direction', venue: 'Science', where: '233:1416–1419', topic: 'foundations' },
  { id: 'mackenzie1992', authors: 'MacKenzie IS', year: 1992, title: "Fitts' law as a research and design tool in human-computer interaction", venue: 'Human–Computer Interaction', where: '7:91–139', topic: 'foundations' },
  { id: 'lebedev2006', authors: 'Lebedev MA, Nicolelis MAL', year: 2006, title: 'Brain–machine interfaces: past, present and future', venue: 'Trends in Neurosciences', where: '29(9):536–546', topic: 'foundations' },
  { id: 'wolpaw2002', authors: 'Wolpaw JR, Birbaumer N, McFarland DJ, et al.', year: 2002, title: 'Brain–computer interfaces for communication and control', venue: 'Clinical Neurophysiology', where: '113(6):767–791', topic: 'foundations' },
  { id: 'farwell1988', authors: 'Farwell LA, Donchin E', year: 1988, title: 'Talking off the top of your head: toward a mental prosthesis utilizing event-related brain potentials', venue: 'Electroencephalography and Clinical Neurophysiology', where: '70(6):510–523', topic: 'foundations' },
  { id: 'schalk2004', authors: 'Schalk G, McFarland DJ, Hinterberger T, et al.', year: 2004, title: 'BCI2000: a general-purpose brain-computer interface (BCI) system', venue: 'IEEE Transactions on Biomedical Engineering', where: '51(6):1034–1043', topic: 'foundations' },

  // ── acquisition and spike sorting ──
  { id: 'buzsaki2012', authors: 'Buzsáki G, Anastassiou CA, Koch C', year: 2012, title: 'The origin of extracellular fields and currents — EEG, ECoG, LFP and spikes', venue: 'Nature Reviews Neuroscience', where: '13:407–420', topic: 'acquisition' },
  { id: 'jun2017', authors: 'Jun JJ, Steinmetz NA, Siegle JH, et al.', year: 2017, title: 'Fully integrated silicon probes for high-density recording of neural activity', venue: 'Nature', where: '551:232–236', topic: 'acquisition' },
  { id: 'steinmetz2021', authors: 'Steinmetz NA, Aydin C, Lebedeva A, et al.', year: 2021, title: 'Neuropixels 2.0: a miniaturized high-density probe for stable, long-term brain recordings', venue: 'Science', where: '372:eabf4588', topic: 'acquisition' },
  { id: 'ludwig2009', authors: 'Ludwig KA, Miriani RM, Langhals NB, et al.', year: 2009, title: 'Using a common average reference to improve cortical neuron recordings from microelectrode arrays', venue: 'Journal of Neurophysiology', where: '101(3):1679–1689', topic: 'acquisition' },
  { id: 'quiroga2004', authors: 'Quiroga RQ, Nadasdy Z, Ben-Shaul Y', year: 2004, title: 'Unsupervised spike detection and sorting with wavelets and superparamagnetic clustering', venue: 'Neural Computation', where: '16(8):1661–1687', topic: 'acquisition' },
  { id: 'rey2015', authors: 'Rey HG, Pedreira C, Quian Quiroga R', year: 2015, title: 'Past, present and future of spike sorting techniques', venue: 'Brain Research Bulletin', where: '119:106–117', topic: 'acquisition' },
  { id: 'pachitariu2016', authors: 'Pachitariu M, Steinmetz N, Kadir S, et al.', year: 2016, title: 'Fast and accurate spike sorting of high-channel count probes with KiloSort', venue: 'Advances in Neural Information Processing Systems 29 (NeurIPS)', topic: 'acquisition' },
  { id: 'buccino2020', authors: 'Buccino AP, Hurwitz CL, Garcia S, et al.', year: 2020, title: 'SpikeInterface, a unified framework for spike sorting', venue: 'eLife', where: '9:e61834', topic: 'acquisition' },
  { id: 'stevenson2011', authors: 'Stevenson IH, Kording KP', year: 2011, title: 'How advances in neural recording affect data analysis', venue: 'Nature Neuroscience', where: '14:139–142', topic: 'acquisition' },

  // ── decoding ──
  { id: 'serruya2002', authors: 'Serruya MD, Hatsopoulos NG, Paninski L, et al.', year: 2002, title: 'Instant neural control of a movement signal', venue: 'Nature', where: '416:141–142', topic: 'decoding' },
  { id: 'wu2006', authors: 'Wu W, Gao Y, Bienenstock E, et al.', year: 2006, title: 'Bayesian population decoding of motor cortical activity using a Kalman filter', venue: 'Neural Computation', where: '18(1):80–118', topic: 'decoding' },
  { id: 'gilja2012', authors: 'Gilja V, Nuyujukian P, Chestek CA, et al.', year: 2012, title: 'A high-performance neural prosthesis enabled by control algorithm design', venue: 'Nature Neuroscience', where: '15:1752–1757', topic: 'decoding' },
  { id: 'sussillo2012', authors: 'Sussillo D, Nuyujukian P, Fan JM, et al.', year: 2012, title: 'A recurrent neural network for closed-loop intracortical brain–machine interface decoders', venue: 'Journal of Neural Engineering', where: '9(2):026027', topic: 'decoding' },
  { id: 'yu2009', authors: 'Yu BM, Cunningham JP, Santhanam G, et al.', year: 2009, title: 'Gaussian-process factor analysis for low-dimensional single-trial analysis of neural population activity', venue: 'Journal of Neurophysiology', where: '102(1):614–635', topic: 'decoding' },
  { id: 'churchland2012', authors: 'Churchland MM, Cunningham JP, Kaufman MT, et al.', year: 2012, title: 'Neural population dynamics during reaching', venue: 'Nature', where: '487:51–56', topic: 'decoding' },
  { id: 'cunningham2014', authors: 'Cunningham JP, Yu BM', year: 2014, title: 'Dimensionality reduction for large-scale neural recordings', venue: 'Nature Neuroscience', where: '17:1500–1509', topic: 'decoding' },
  { id: 'pandarinath2018', authors: "Pandarinath C, O'Shea DJ, Collins J, et al.", year: 2018, title: 'Inferring single-trial neural population dynamics using sequential auto-encoders', venue: 'Nature Methods', where: '15:805–815', topic: 'decoding' },
  { id: 'glaser2020', authors: 'Glaser JI, Benjamin AS, Chowdhury RH, et al.', year: 2020, title: 'Machine learning for neural decoding', venue: 'eNeuro', where: '7(4)', topic: 'decoding' },
  { id: 'pei2021', authors: 'Pei F, Ye J, Zoltowski D, et al.', year: 2021, title: "Neural Latents Benchmark '21: evaluating latent dynamics models of spiking neural populations", venue: 'NeurIPS Datasets and Benchmarks Track', topic: 'decoding' },
  { id: 'willett2021', authors: 'Willett FR, Avansino DT, Hochberg LR, et al.', year: 2021, title: 'High-performance brain-to-text communication via handwriting', venue: 'Nature', where: '593:249–254', topic: 'decoding' },
  { id: 'willett2023', authors: 'Willett FR, Kunz EM, Fan C, et al.', year: 2023, title: 'A high-performance speech neuroprosthesis', venue: 'Nature', where: '620:1031–1036', topic: 'decoding' },
  { id: 'metzger2023', authors: 'Metzger SL, Littlejohn KT, Silva AB, et al.', year: 2023, title: 'A high-performance neuroprosthesis for speech decoding and avatar control', venue: 'Nature', where: '620:1037–1046', topic: 'decoding' },

  // ── closed loop, calibration and drift ──
  { id: 'taylor2002', authors: 'Taylor DM, Tillery SIH, Schwartz AB', year: 2002, title: 'Direct cortical control of 3D neuroprosthetic devices', venue: 'Science', where: '296:1829–1832', topic: 'closed-loop' },
  { id: 'carmena2003', authors: 'Carmena JM, Lebedev MA, Crist RE, et al.', year: 2003, title: 'Learning to control a brain–machine interface for reaching and grasping by primates', venue: 'PLoS Biology', where: '1(2):e42', topic: 'closed-loop' },
  { id: 'ganguly2009', authors: 'Ganguly K, Carmena JM', year: 2009, title: 'Emergence of a stable cortical map for neuroprosthetic control', venue: 'PLoS Biology', where: '7(7):e1000153', topic: 'closed-loop' },
  { id: 'cunningham2011', authors: 'Cunningham JP, Nuyujukian P, Gilja V, et al.', year: 2011, title: 'A closed-loop human simulator for investigating the role of feedback control in brain-machine interfaces', venue: 'Journal of Neurophysiology', where: '105(4):1932–1949', topic: 'closed-loop' },
  { id: 'orsborn2012', authors: 'Orsborn AL, Dangi S, Moorman HG, Carmena JM', year: 2012, title: 'Closed-loop decoder adaptation on intermediate time-scales facilitates rapid BMI performance improvements independent of decoder initialization conditions', venue: 'IEEE Transactions on Neural Systems and Rehabilitation Engineering', where: '20(4):468–477', topic: 'closed-loop' },
  { id: 'dangi2013', authors: 'Dangi S, Orsborn AL, Moorman HG, Carmena JM', year: 2013, title: 'Design and analysis of closed-loop decoder adaptation algorithms for brain-machine interfaces', venue: 'Neural Computation', where: '25(7):1693–1731', topic: 'closed-loop' },
  { id: 'orsborn2014', authors: 'Orsborn AL, Moorman HG, Overduin SA, et al.', year: 2014, title: 'Closed-loop decoder adaptation shapes neural plasticity for skillful neuroprosthetic control', venue: 'Neuron', where: '82(6):1380–1393', topic: 'closed-loop' },
  { id: 'shenoy2014', authors: 'Shenoy KV, Carmena JM', year: 2014, title: 'Combining decoder design and neural adaptation in brain-machine interfaces', venue: 'Neuron', where: '84(4):665–680', topic: 'closed-loop' },
  { id: 'chestek2011', authors: 'Chestek CA, Gilja V, Nuyujukian P, et al.', year: 2011, title: 'Long-term stability of neural prosthetic control signals from silicon cortical arrays in rhesus macaque motor cortex', venue: 'Journal of Neural Engineering', where: '8(4):045005', topic: 'closed-loop' },
  { id: 'perge2013', authors: 'Perge JA, Homer ML, Malik WQ, et al.', year: 2013, title: 'Intra-day signal instabilities affect decoding performance in an intracortical neural interface system', venue: 'Journal of Neural Engineering', where: '10(3):036004', topic: 'closed-loop' },
  { id: 'jarosiewicz2015', authors: 'Jarosiewicz B, Sarma AA, Bacher D, et al.', year: 2015, title: 'Virtual typing by people with tetraplegia using a self-calibrating intracortical brain-computer interface', venue: 'Science Translational Medicine', where: '7(313):313ra179', topic: 'closed-loop' },
  { id: 'sussillo2016', authors: 'Sussillo D, Stavisky SD, Kao JC, et al.', year: 2016, title: 'Making brain–machine interfaces robust to future neural variability', venue: 'Nature Communications', where: '7:13749', topic: 'closed-loop' },
  { id: 'gallego2020', authors: 'Gallego JA, Perich MG, Chowdhury RH, et al.', year: 2020, title: 'Long-term stability of cortical population dynamics underlying consistent behavior', venue: 'Nature Neuroscience', where: '23:260–270', topic: 'closed-loop' },
  { id: 'degenhart2020', authors: 'Degenhart AD, Bishop WE, Oby ER, et al.', year: 2020, title: 'Stabilization of a brain–computer interface via the alignment of low-dimensional spaces of neural activity', venue: 'Nature Biomedical Engineering', where: '4:672–685', topic: 'closed-loop' },

  // ── evaluation ──
  { id: 'kriegeskorte2009', authors: 'Kriegeskorte N, Simmons WK, Bellgowan PSF, Baker CI', year: 2009, title: 'Circular analysis in systems neuroscience: the dangers of double dipping', venue: 'Nature Neuroscience', where: '12:535–540', topic: 'evaluation' },
  { id: 'yuan2013', authors: 'Yuan P, Gao X, Allison B, et al.', year: 2013, title: 'A study of the existing problems of estimating the information transfer rate in online brain–computer interfaces', venue: 'Journal of Neural Engineering', where: '10(2):026014', topic: 'evaluation' },
  { id: 'thompson2014', authors: 'Thompson DE, Quitadamo LR, Mainardi L, et al.', year: 2014, title: 'Performance measurement for brain–computer or brain–machine interfaces: a tutorial', venue: 'Journal of Neural Engineering', where: '11(3):035001', topic: 'evaluation' },
  { id: 'combrisson2015', authors: 'Combrisson E, Jerbi K', year: 2015, title: 'Exceeding chance level by chance: the caveat of theoretical chance levels in brain signal classification and statistical assessment of decoding accuracy', venue: 'Journal of Neuroscience Methods', where: '250:126–136', topic: 'evaluation' },
  { id: 'varoquaux2018', authors: 'Varoquaux G', year: 2018, title: 'Cross-validation failure: small sample sizes lead to large error bars', venue: 'NeuroImage', where: '180:68–77', topic: 'evaluation' },
  { id: 'lotte2018', authors: 'Lotte F, Bougrain L, Cichocki A, et al.', year: 2018, title: 'A review of classification algorithms for EEG-based brain–computer interfaces: a 10 year update', venue: 'Journal of Neural Engineering', where: '15(3):031005', topic: 'evaluation' },
  { id: 'gebru2021', authors: 'Gebru T, Morgenstern J, Vecchione B, et al.', year: 2021, title: 'Datasheets for datasets', venue: 'Communications of the ACM', where: '64(12):86–92', topic: 'evaluation' },
  { id: 'mitchell2019', authors: 'Mitchell M, Wu S, Zaldivar A, et al.', year: 2019, title: 'Model cards for model reporting', venue: 'Proceedings of the Conference on Fairness, Accountability, and Transparency (FAT*)', where: '220–229', topic: 'evaluation' },

  // ── the atlas ──
  { id: 'hubel1959', authors: 'Hubel DH, Wiesel TN', year: 1959, title: "Receptive fields of single neurones in the cat's striate cortex", venue: 'Journal of Physiology', where: '148:574–591', topic: 'regions' },
  { id: 'okeefe1971', authors: "O'Keefe J, Dostrovsky J", year: 1971, title: 'The hippocampus as a spatial map', venue: 'Brain Research', where: '34(1):171–175', topic: 'regions' },
  { id: 'zhang1998', authors: 'Zhang K, Ginzburg I, McNaughton BL, Sejnowski TJ', year: 1998, title: 'Interpreting neuronal population activity by reconstruction: unified framework with application to hippocampal place cells', venue: 'Journal of Neurophysiology', where: '79(2):1017–1044', topic: 'regions' },
  { id: 'wolpert1998', authors: 'Wolpert DM, Miall RC, Kawato M', year: 1998, title: 'Internal models in the cerebellum', venue: 'Trends in Cognitive Sciences', where: '2(9):338–347', topic: 'regions' },
  { id: 'miller2001', authors: 'Miller EK, Cohen JD', year: 2001, title: 'An integrative theory of prefrontal cortex function', venue: 'Annual Review of Neuroscience', where: '24:167–202', topic: 'regions' },
  { id: 'sherman2001', authors: 'Sherman SM, Guillery RW', year: 2001, title: 'Exploring the Thalamus', venue: 'Academic Press', topic: 'regions' },
  { id: 'musallam2004', authors: 'Musallam S, Corneil BD, Greger B, et al.', year: 2004, title: 'Cognitive control signals for neural prosthetics', venue: 'Science', where: '305:258–262', topic: 'regions' },
  { id: 'kay2008', authors: 'Kay KN, Naselaris T, Prenger RJ, Gallant JL', year: 2008, title: 'Identifying natural images from human brain activity', venue: 'Nature', where: '452:352–355', topic: 'regions' },
  { id: 'rigotti2013', authors: 'Rigotti M, Barak O, Warden MR, et al.', year: 2013, title: 'The importance of mixed selectivity in complex cognitive tasks', venue: 'Nature', where: '497:585–590', topic: 'regions' },
  { id: 'huth2016', authors: 'Huth AG, de Heer WA, Griffiths TL, et al.', year: 2016, title: 'Natural speech reveals the semantic maps that tile human cerebral cortex', venue: 'Nature', where: '532:453–458', topic: 'regions' },
  { id: 'flesher2016', authors: 'Flesher SN, Collinger JL, Foldes ST, et al.', year: 2016, title: 'Intracortical microstimulation of human somatosensory cortex', venue: 'Science Translational Medicine', where: '8(361):361ra141', topic: 'regions' },
  { id: 'tang2023', authors: 'Tang J, LeBel A, Jain S, Huth AG', year: 2023, title: 'Semantic reconstruction of continuous language from non-invasive brain recordings', venue: 'Nature Neuroscience', where: '26:858–866', topic: 'regions' },

  // ── ethics and governance ──
  { id: 'ienca2017', authors: 'Ienca M, Andorno R', year: 2017, title: 'Towards new human rights in the age of neuroscience and neurotechnology', venue: 'Life Sciences, Society and Policy', where: '13:5', topic: 'ethics' },
  { id: 'yuste2017', authors: 'Yuste R, Goering S, Agüera y Arcas B, et al.', year: 2017, title: 'Four ethical priorities for neurotechnologies and AI', venue: 'Nature', where: '551:159–163', topic: 'ethics' },
  { id: 'oecd2019', authors: 'OECD', year: 2019, title: 'Recommendation of the Council on Responsible Innovation in Neurotechnology', venue: 'OECD Legal Instruments, OECD/LEGAL/0457', topic: 'ethics' },
  { id: 'dwork2014', authors: 'Dwork C, Roth A', year: 2014, title: 'The algorithmic foundations of differential privacy', venue: 'Foundations and Trends in Theoretical Computer Science', where: '9(3–4):211–407', topic: 'ethics' },
] as const satisfies readonly Citation[];

export type CitationId = (typeof CITATIONS)[number]['id'];

const BY_ID = new Map<string, Citation>(CITATIONS.map((c) => [c.id, c]));

export function citation(id: CitationId): Citation {
  return BY_ID.get(id)!;
}

/** "Gilja et al. 2012" — the short form used in running text. */
export function shortCite(id: CitationId): string {
  const c = citation(id);
  const first = c.authors.split(',')[0]!.replace(/\s+[A-Z]+$/, '');
  const many = c.authors.includes('et al.') || c.authors.split(',').length > 2;
  const two = !many && c.authors.split(',').length === 2;
  const second = two ? c.authors.split(',')[1]!.trim().replace(/\s+[A-Z]+$/, '') : '';
  return `${first}${many ? ' et al.' : two ? ` & ${second}` : ''} ${c.year}`;
}
