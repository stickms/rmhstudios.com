/**
 * The published work the microsite cites. These are real papers and reports;
 * authors, titles and venues are given as published and are not translated (a
 * citation has to match the record). What each one is cited FOR is translated
 * in `useReferenceNotes` (pages/OpenProblemsPage.tsx).
 *
 * Only details we are confident of are given: no page numbers where unsure.
 * `url` is a DOI resolver or the venue's page.
 */
export type RefId =
  | 'hodgkin-huxley-1952'
  | 'izhikevich-2003'
  | 'brunel-2000'
  | 'potjans-diesmann-2014'
  | 'markram-2015'
  | 'white-1986'
  | 'dorkenwald-2024'
  | 'azevedo-2009'
  | 'furber-2014'
  | 'merolla-2014'
  | 'davies-2018'
  | 'stimberg-2019'
  | 'gewaltig-2007'
  | 'sandberg-bostrom-2008';

export interface Reference {
  id: RefId;
  /** The short inline form, e.g. "Brunel 2000". */
  cite: string;
  authors: string;
  year: number;
  title: string;
  venue: string;
  url: string;
  /** Which of the six open problems (1 to 6, in the order of the Open problems page) this work bears on. */
  problems: readonly number[];
}

export const REFERENCES: Record<RefId, Reference> = {
  'hodgkin-huxley-1952': {
    id: 'hodgkin-huxley-1952',
    cite: 'Hodgkin & Huxley 1952',
    authors: 'Hodgkin, A. L. & Huxley, A. F.',
    year: 1952,
    title: 'A quantitative description of membrane current and its application to conduction and excitation in nerve',
    venue: 'The Journal of Physiology 117',
    url: 'https://doi.org/10.1113/jphysiol.1952.sp004764',
    problems: [3],
  },
  'izhikevich-2003': {
    id: 'izhikevich-2003',
    cite: 'Izhikevich 2003',
    authors: 'Izhikevich, E. M.',
    year: 2003,
    title: 'Simple model of spiking neurons',
    venue: 'IEEE Transactions on Neural Networks 14',
    url: 'https://doi.org/10.1109/TNN.2003.820440',
    problems: [2, 3],
  },
  'brunel-2000': {
    id: 'brunel-2000',
    cite: 'Brunel 2000',
    authors: 'Brunel, N.',
    year: 2000,
    title: 'Dynamics of sparsely connected networks of excitatory and inhibitory spiking neurons',
    venue: 'Journal of Computational Neuroscience 8',
    url: 'https://doi.org/10.1023/A:1008925309027',
    problems: [2, 4],
  },
  'potjans-diesmann-2014': {
    id: 'potjans-diesmann-2014',
    cite: 'Potjans & Diesmann 2014',
    authors: 'Potjans, T. C. & Diesmann, M.',
    year: 2014,
    title:
      'The cell-type specific cortical microcircuit: relating structure and activity in a full-scale spiking network model',
    venue: 'Cerebral Cortex 24',
    url: 'https://doi.org/10.1093/cercor/bhs358',
    problems: [3, 5],
  },
  'markram-2015': {
    id: 'markram-2015',
    cite: 'Markram et al. 2015',
    authors: 'Markram, H. et al.',
    year: 2015,
    title: 'Reconstruction and simulation of neocortical microcircuitry',
    venue: 'Cell 163',
    url: 'https://doi.org/10.1016/j.cell.2015.09.029',
    problems: [2, 3],
  },
  'white-1986': {
    id: 'white-1986',
    cite: 'White et al. 1986',
    authors: 'White, J. G., Southgate, E., Thomson, J. N. & Brenner, S.',
    year: 1986,
    title: 'The structure of the nervous system of the nematode Caenorhabditis elegans',
    venue: 'Philosophical Transactions of the Royal Society B 314',
    url: 'https://doi.org/10.1098/rstb.1986.0056',
    problems: [1, 6],
  },
  'dorkenwald-2024': {
    id: 'dorkenwald-2024',
    cite: 'Dorkenwald et al. 2024',
    authors: 'Dorkenwald, S. et al.',
    year: 2024,
    title: 'Neuronal wiring diagram of an adult brain',
    venue: 'Nature 634',
    url: 'https://doi.org/10.1038/s41586-024-07558-y',
    problems: [1, 6],
  },
  'azevedo-2009': {
    id: 'azevedo-2009',
    cite: 'Azevedo et al. 2009',
    authors: 'Azevedo, F. A. C. et al.',
    year: 2009,
    title:
      'Equal numbers of neuronal and nonneuronal cells make the human brain an isometrically scaled-up primate brain',
    venue: 'Journal of Comparative Neurology 513',
    url: 'https://doi.org/10.1002/cne.21974',
    problems: [5, 6],
  },
  'furber-2014': {
    id: 'furber-2014',
    cite: 'Furber et al. 2014',
    authors: 'Furber, S. B. et al.',
    year: 2014,
    title: 'The SpiNNaker project',
    venue: 'Proceedings of the IEEE 102',
    url: 'https://doi.org/10.1109/JPROC.2014.2304638',
    problems: [5],
  },
  'merolla-2014': {
    id: 'merolla-2014',
    cite: 'Merolla et al. 2014',
    authors: 'Merolla, P. A. et al.',
    year: 2014,
    title: 'A million spiking-neuron integrated circuit with a scalable communication network and interface',
    venue: 'Science 345',
    url: 'https://doi.org/10.1126/science.1254642',
    problems: [5],
  },
  'davies-2018': {
    id: 'davies-2018',
    cite: 'Davies et al. 2018',
    authors: 'Davies, M. et al.',
    year: 2018,
    title: 'Loihi: a neuromorphic manycore processor with on-chip learning',
    venue: 'IEEE Micro 38',
    url: 'https://doi.org/10.1109/MM.2018.112130359',
    problems: [5],
  },
  'stimberg-2019': {
    id: 'stimberg-2019',
    cite: 'Stimberg et al. 2019',
    authors: 'Stimberg, M., Brette, R. & Goodman, D. F. M.',
    year: 2019,
    title: 'Brian 2, an intuitive and efficient neural simulator',
    venue: 'eLife 8',
    url: 'https://doi.org/10.7554/eLife.47314',
    problems: [4],
  },
  'gewaltig-2007': {
    id: 'gewaltig-2007',
    cite: 'Gewaltig & Diesmann 2007',
    authors: 'Gewaltig, M.-O. & Diesmann, M.',
    year: 2007,
    title: 'NEST (NEural Simulation Tool)',
    venue: 'Scholarpedia 2',
    url: 'https://doi.org/10.4249/scholarpedia.1430',
    problems: [4, 5],
  },
  'sandberg-bostrom-2008': {
    id: 'sandberg-bostrom-2008',
    cite: 'Sandberg & Bostrom 2008',
    authors: 'Sandberg, A. & Bostrom, N.',
    year: 2008,
    title: 'Whole brain emulation: a roadmap',
    venue: 'Technical Report 2008-3, Future of Humanity Institute, University of Oxford',
    url: 'https://www.fhi.ox.ac.uk/brain-emulation-roadmap-report.pdf',
    problems: [3, 4, 6],
  },
};

export const REF_IDS = Object.keys(REFERENCES) as RefId[];
