/**
 * The published work the brain lab follows. Real papers and books, with authors, titles and venues as published
 * (not translated: a citation has to match the record) and DOIs checked against Crossref on 2026-12-13. What each
 * is cited for is translated on the page (components/rmhtech/lab/text.ts).
 */
export type SourceId =
  | 'dupre-yuste-2017'
  | 'bosch-2017'
  | 'satterlie-2011'
  | 'arendt-2016'
  | 'chalfie-1985'
  | 'white-1986'
  | 'goodman-1998'
  | 'wen-2012'
  | 'heisenberg-2003'
  | 'caron-2013'
  | 'lin-2014'
  | 'aso-2014'
  | 'brown-1911'
  | 'grillner-2003'
  | 'marder-bucher-2001'
  | 'kiehn-2016'
  | 'isa-2021'
  | 'striedter-2006'
  | 'izhikevich-edelman-2008'
  | 'izhikevich-2003'
  | 'izhikevich-2004'
  | 'redgrave-1999'
  | 'gurney-2001'
  | 'grillner-robertson-2016'
  | 'van-vreeswijk-1996'
  | 'brunel-2000'
  | 'song-2000'
  | 'bi-poo-1998'
  | 'faisal-2008'
  | 'stanley-2002'
  | 'ohno-1970'
  | 'sims-1994'
  | 'gerstner-2014';

export interface Source {
  id: SourceId;
  authors: string;
  year: number;
  title: string;
  venue: string;
  url: string;
}

const doi = (d: string) => `https://doi.org/${d}`;

export const SOURCES: Record<SourceId, Source> = {
  'dupre-yuste-2017': {
    id: 'dupre-yuste-2017',
    authors: 'Dupre, C. & Yuste, R.',
    year: 2017,
    title: 'Non-overlapping neural networks in Hydra vulgaris',
    venue: 'Current Biology 27',
    url: doi('10.1016/j.cub.2017.02.049'),
  },
  'bosch-2017': {
    id: 'bosch-2017',
    authors: 'Bosch, T. C. G., Klimovich, A., Domazet-Lošo, T. et al.',
    year: 2017,
    title: 'Back to the basics: cnidarians start to fire',
    venue: 'Trends in Neurosciences 40',
    url: doi('10.1016/j.tins.2016.11.005'),
  },
  'satterlie-2011': {
    id: 'satterlie-2011',
    authors: 'Satterlie, R. A.',
    year: 2011,
    title: 'Do jellyfish have central nervous systems?',
    venue: 'Journal of Experimental Biology 214',
    url: doi('10.1242/jeb.043687'),
  },
  'arendt-2016': {
    id: 'arendt-2016',
    authors: 'Arendt, D., Tosches, M. A. & Marlow, H.',
    year: 2016,
    title: 'From nerve net to nerve ring, nerve cord and brain: evolution of the nervous system',
    venue: 'Nature Reviews Neuroscience 17',
    url: doi('10.1038/nrn.2015.15'),
  },
  'chalfie-1985': {
    id: 'chalfie-1985',
    authors: 'Chalfie, M., Sulston, J. E., White, J. G., Southgate, E., Thomson, J. N. & Brenner, S.',
    year: 1985,
    title: 'The neural circuit for touch sensitivity in Caenorhabditis elegans',
    venue: 'The Journal of Neuroscience 5',
    url: doi('10.1523/JNEUROSCI.05-04-00956.1985'),
  },
  'white-1986': {
    id: 'white-1986',
    authors: 'White, J. G., Southgate, E., Thomson, J. N. & Brenner, S.',
    year: 1986,
    title: 'The structure of the nervous system of the nematode Caenorhabditis elegans',
    venue: 'Philosophical Transactions of the Royal Society of London B 314',
    url: doi('10.1098/rstb.1986.0056'),
  },
  'goodman-1998': {
    id: 'goodman-1998',
    authors: 'Goodman, M. B., Hall, D. H., Avery, L. & Lockery, S. R.',
    year: 1998,
    title: 'Active currents regulate sensitivity and dynamic range in C. elegans neurons',
    venue: 'Neuron 20',
    url: doi('10.1016/S0896-6273(00)81014-4'),
  },
  'wen-2012': {
    id: 'wen-2012',
    authors: 'Wen, Q., Po, M. D., Hulme, E. et al.',
    year: 2012,
    title: 'Proprioceptive coupling within motor neurons drives C. elegans forward locomotion',
    venue: 'Neuron 76',
    url: doi('10.1016/j.neuron.2012.08.039'),
  },
  'heisenberg-2003': {
    id: 'heisenberg-2003',
    authors: 'Heisenberg, M.',
    year: 2003,
    title: 'Mushroom body memoir: from maps to models',
    venue: 'Nature Reviews Neuroscience 4',
    url: doi('10.1038/nrn1074'),
  },
  'caron-2013': {
    id: 'caron-2013',
    authors: 'Caron, S. J. C., Ruta, V., Abbott, L. F. & Axel, R.',
    year: 2013,
    title: 'Random convergence of olfactory inputs in the Drosophila mushroom body',
    venue: 'Nature 497',
    url: doi('10.1038/nature12063'),
  },
  'lin-2014': {
    id: 'lin-2014',
    authors: 'Lin, A. C., Bygrave, A. M., de Calignon, A., Lee, T. & Miesenböck, G.',
    year: 2014,
    title: 'Sparse, decorrelated odor coding in the mushroom body enhances learned odor discrimination',
    venue: 'Nature Neuroscience 17',
    url: doi('10.1038/nn.3660'),
  },
  'aso-2014': {
    id: 'aso-2014',
    authors: 'Aso, Y., Hattori, D., Yu, Y. et al.',
    year: 2014,
    title: 'The neuronal architecture of the mushroom body provides a logic for associative learning',
    venue: 'eLife 3',
    url: doi('10.7554/eLife.04577'),
  },
  'brown-1911': {
    id: 'brown-1911',
    authors: 'Brown, T. G.',
    year: 1911,
    title: 'The intrinsic factors in the act of progression in the mammal',
    venue: 'Proceedings of the Royal Society of London B 84',
    url: doi('10.1098/rspb.1911.0077'),
  },
  'grillner-2003': {
    id: 'grillner-2003',
    authors: 'Grillner, S.',
    year: 2003,
    title: 'The motor infrastructure: from ion channels to neuronal networks',
    venue: 'Nature Reviews Neuroscience 4',
    url: doi('10.1038/nrn1137'),
  },
  'marder-bucher-2001': {
    id: 'marder-bucher-2001',
    authors: 'Marder, E. & Bucher, D.',
    year: 2001,
    title: 'Central pattern generators and the control of rhythmic movements',
    venue: 'Current Biology 11',
    url: doi('10.1016/S0960-9822(01)00581-4'),
  },
  'kiehn-2016': {
    id: 'kiehn-2016',
    authors: 'Kiehn, O.',
    year: 2016,
    title: 'Decoding the organization of spinal circuits that control locomotion',
    venue: 'Nature Reviews Neuroscience 17',
    url: doi('10.1038/nrn.2016.9'),
  },
  'isa-2021': {
    id: 'isa-2021',
    authors: 'Isa, T., Marquez-Legorreta, E., Grillner, S. & Scott, E. K.',
    year: 2021,
    title: 'The tectum/superior colliculus as the vertebrate solution for spatial sensory integration and action',
    venue: 'Current Biology 31',
    url: doi('10.1016/j.cub.2021.04.001'),
  },
  'striedter-2006': {
    id: 'striedter-2006',
    authors: 'Striedter, G. F.',
    year: 2006,
    title: 'Précis of Principles of Brain Evolution',
    venue: 'Behavioral and Brain Sciences 29',
    url: doi('10.1017/S0140525X06009010'),
  },
  'izhikevich-edelman-2008': {
    id: 'izhikevich-edelman-2008',
    authors: 'Izhikevich, E. M. & Edelman, G. M.',
    year: 2008,
    title: 'Large-scale model of mammalian thalamocortical systems',
    venue: 'Proceedings of the National Academy of Sciences 105',
    url: doi('10.1073/pnas.0712231105'),
  },
  'izhikevich-2003': {
    id: 'izhikevich-2003',
    authors: 'Izhikevich, E. M.',
    year: 2003,
    title: 'Simple model of spiking neurons',
    venue: 'IEEE Transactions on Neural Networks 14',
    url: doi('10.1109/TNN.2003.820440'),
  },
  'izhikevich-2004': {
    id: 'izhikevich-2004',
    authors: 'Izhikevich, E. M.',
    year: 2004,
    title: 'Which model to use for cortical spiking neurons?',
    venue: 'IEEE Transactions on Neural Networks 15',
    url: doi('10.1109/TNN.2004.832719'),
  },
  'redgrave-1999': {
    id: 'redgrave-1999',
    authors: 'Redgrave, P., Prescott, T. J. & Gurney, K.',
    year: 1999,
    title: 'The basal ganglia: a vertebrate solution to the selection problem?',
    venue: 'Neuroscience 89',
    url: doi('10.1016/S0306-4522(98)00319-4'),
  },
  'gurney-2001': {
    id: 'gurney-2001',
    authors: 'Gurney, K., Prescott, T. J. & Redgrave, P.',
    year: 2001,
    title: 'A computational model of action selection in the basal ganglia. I. A new functional anatomy',
    venue: 'Biological Cybernetics 84',
    url: doi('10.1007/PL00007984'),
  },
  'grillner-robertson-2016': {
    id: 'grillner-robertson-2016',
    authors: 'Grillner, S. & Robertson, B.',
    year: 2016,
    title: 'The basal ganglia over 500 million years',
    venue: 'Current Biology 26',
    url: doi('10.1016/j.cub.2016.06.041'),
  },
  'van-vreeswijk-1996': {
    id: 'van-vreeswijk-1996',
    authors: 'van Vreeswijk, C. & Sompolinsky, H.',
    year: 1996,
    title: 'Chaos in neuronal networks with balanced excitatory and inhibitory activity',
    venue: 'Science 274',
    url: doi('10.1126/science.274.5293.1724'),
  },
  'brunel-2000': {
    id: 'brunel-2000',
    authors: 'Brunel, N.',
    year: 2000,
    title: 'Dynamics of sparsely connected networks of excitatory and inhibitory spiking neurons',
    venue: 'Journal of Computational Neuroscience 8',
    url: doi('10.1023/A:1008925309027'),
  },
  'song-2000': {
    id: 'song-2000',
    authors: 'Song, S., Miller, K. D. & Abbott, L. F.',
    year: 2000,
    title: 'Competitive Hebbian learning through spike-timing-dependent synaptic plasticity',
    venue: 'Nature Neuroscience 3',
    url: doi('10.1038/78829'),
  },
  'bi-poo-1998': {
    id: 'bi-poo-1998',
    authors: 'Bi, G.-Q. & Poo, M.-M.',
    year: 1998,
    title:
      'Synaptic modifications in cultured hippocampal neurons: dependence on spike timing, synaptic strength, and postsynaptic cell type',
    venue: 'The Journal of Neuroscience 18',
    url: doi('10.1523/JNEUROSCI.18-24-10464.1998'),
  },
  'faisal-2008': {
    id: 'faisal-2008',
    authors: 'Faisal, A. A., Selen, L. P. J. & Wolpert, D. M.',
    year: 2008,
    title: 'Noise in the nervous system',
    venue: 'Nature Reviews Neuroscience 9',
    url: doi('10.1038/nrn2258'),
  },
  'stanley-2002': {
    id: 'stanley-2002',
    authors: 'Stanley, K. O. & Miikkulainen, R.',
    year: 2002,
    title: 'Evolving neural networks through augmenting topologies',
    venue: 'Evolutionary Computation 10',
    url: doi('10.1162/106365602320169811'),
  },
  'ohno-1970': {
    id: 'ohno-1970',
    authors: 'Ohno, S.',
    year: 1970,
    title: 'Evolution by Gene Duplication',
    venue: 'Springer',
    url: doi('10.1007/978-3-642-86659-3'),
  },
  'sims-1994': {
    id: 'sims-1994',
    authors: 'Sims, K.',
    year: 1994,
    title: 'Evolving virtual creatures',
    venue: 'Proceedings of SIGGRAPH 94',
    url: doi('10.1145/192161.192167'),
  },
  'gerstner-2014': {
    id: 'gerstner-2014',
    authors: 'Gerstner, W., Kistler, W. M., Naud, R. & Paninski, L.',
    year: 2014,
    title: 'Neuronal Dynamics: From Single Neurons to Networks and Models of Cognition',
    venue: 'Cambridge University Press',
    url: doi('10.1017/CBO9781107447615'),
  },
};

/** The order the sources are listed on the page: the kernel, the noise, the presets along the path, then Evolve. */
export const SOURCE_ORDER: readonly SourceId[] = [
  'gerstner-2014',
  'izhikevich-2003',
  'izhikevich-2004',
  'brunel-2000',
  'van-vreeswijk-1996',
  'faisal-2008',
  'bi-poo-1998',
  'song-2000',
  'dupre-yuste-2017',
  'bosch-2017',
  'satterlie-2011',
  'arendt-2016',
  'chalfie-1985',
  'white-1986',
  'goodman-1998',
  'wen-2012',
  'heisenberg-2003',
  'caron-2013',
  'lin-2014',
  'aso-2014',
  'brown-1911',
  'grillner-2003',
  'marder-bucher-2001',
  'kiehn-2016',
  'isa-2021',
  'striedter-2006',
  'izhikevich-edelman-2008',
  'redgrave-1999',
  'gurney-2001',
  'grillner-robertson-2016',
  'stanley-2002',
  'ohno-1970',
  'sims-1994',
];
