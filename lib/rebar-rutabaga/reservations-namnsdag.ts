/**
 * Rebar & Rutabaga, the reservation book's name days (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Reservations": "each night shows ... the
 * Swedish name day").
 *
 * The table is the name list (namnlängden) of the Swedish almanac, as Svenska Akademien publishes it in its own
 * almanac: https://www.svenskaakademien.se/svenska-akademien/almanackan/akademialmanackan/namnlista, read 2026-12-17
 * from the data behind that page (the names marked "ingår i namnlängden"; related names that are not in the list are
 * left out). The list is set by Namnlängdskommittén (Svenska Akademien, Institutet för språk och folkminnen and
 * Vitterhetsakademien). Days that carry a feast and no name (Nyårsdagen, Kyndelsmässodagen, Skottdagen, Marie
 * bebådelsedag, Johannes Döparens dag, Allhelgonadagen, Juldagen) are feasts here, not names; so are the feast words
 * that share a day with names (Trettondedag jul, Tjugondedag jul, Värnlösa barns dag).
 *
 * From 2027 six names join the almanac, each sharing an existing day (TV4, "Här är de sex nya namnen i almanackan",
 * read 2026-12-17): Eira with Erika on 24 January, Mio with Bo on 5 June, Vilgot with Algot on 30 July, Cassandra
 * with Sibylla on 20 October, Flora with Viola on 29 October and Zackarias with Isak on 19 December. `nameDay` adds
 * them for 2027 and later.
 *
 * A date is a calendar day with no zone: the name day is the day's, wherever the reader is. Sources:
 * components/rebar-rutabaga/sources/reservations.md.
 */

/** One entry per day, months January to December, `|` between names. 29 February is Skottdagen. */
const DAYS: readonly (readonly string[])[] = [
    // January
    [
      'Nyårsdagen', // 1
      'Svea', // 2
      'Alfred|Alfrida', // 3
      'Rut', // 4
      'Hanna|Hannele', // 5
      'Kasper|Melker|Baltsar|Trettondedag jul', // 6
      'August|Augusta', // 7
      'Erland', // 8
      'Gunnar|Gunder', // 9
      'Sigurd|Sigbritt', // 10
      'Jan|Jannike', // 11
      'Frideborg|Fridolf', // 12
      'Knut|Tjugondedag jul', // 13
      'Felix|Felicia', // 14
      'Laura|Lorentz', // 15
      'Hjalmar|Helmer', // 16
      'Anton|Tony', // 17
      'Hilda|Hildur', // 18
      'Henrik|Henry', // 19
      'Fabian|Sebastian', // 20
      'Agnes|Agneta', // 21
      'Vincent|Viktor', // 22
      'Frej|Freja', // 23
      'Erika', // 24
      'Paul|Pål', // 25
      'Bodil|Boel', // 26
      'Göte|Göta', // 27
      'Karl|Karla', // 28
      'Diana', // 29
      'Gunilla|Gunhild', // 30
      'Ivar|Joar', // 31
    ],
    // February
    [
      'Max|Maximilian', // 1
      'Kyndelsmässodagen', // 2
      'Disa|Hjördis', // 3
      'Ansgar|Anselm', // 4
      'Agata|Agda', // 5
      'Dorotea|Doris', // 6
      'Rikard|Dick', // 7
      'Berta|Bert', // 8
      'Fanny|Franciska', // 9
      'Iris', // 10
      'Yngve|Inge', // 11
      'Evelina|Evy', // 12
      'Agne|Ove', // 13
      'Valentin', // 14
      'Sigfrid', // 15
      'Julia|Julius', // 16
      'Alexandra|Sandra', // 17
      'Frida|Fritiof', // 18
      'Gabriella|Ella', // 19
      'Vivianne', // 20
      'Hilding', // 21
      'Pia', // 22
      'Torsten|Torun', // 23
      'Mattias|Mats', // 24
      'Sigvard|Sivert', // 25
      'Torgny|Torkel', // 26
      'Lage', // 27
      'Maria|Maja', // 28
      'Skottdagen', // 29
    ],
    // March
    [
      'Albin|Elvira', // 1
      'Ernst|Erna', // 2
      'Gunborg|Gunvor', // 3
      'Adrian|Adriana', // 4
      'Tora|Tove', // 5
      'Ebba|Ebbe', // 6
      'Camilla', // 7
      'Siv', // 8
      'Torbjörn|Torleif', // 9
      'Edla|Ada', // 10
      'Edvin|Egon', // 11
      'Viktoria|Regina', // 12
      'Greger', // 13
      'Matilda|Maud', // 14
      'Kristoffer|Christel', // 15
      'Herbert|Gilbert', // 16
      'Gertrud', // 17
      'Edvard|Edmund', // 18
      'Josef|Josefina', // 19
      'Joakim|Kim', // 20
      'Bengt', // 21
      'Kennet|Kent', // 22
      'Gerda|Gerd', // 23
      'Gabriel|Rafael', // 24
      'Marie Bebådelsedag', // 25
      'Emanuel', // 26
      'Rudolf|Ralf', // 27
      'Malkolm|Morgan', // 28
      'Jonas|Jens', // 29
      'Holger|Holmfrid', // 30
      'Ester|Noa(h)', // 31
    ],
    // April
    [
      'Harald|Hervor', // 1
      'Gudmund|Ingemund', // 2
      'Ferdinand|Nanna', // 3
      'Marianne|Marlene', // 4
      'Irene|Irja', // 5
      'Vilhelm', // 6
      'Irma|Irmelin', // 7
      'Nadja|Tanja', // 8
      'Otto|Ottilia', // 9
      'Ingvar|Ingvor', // 10
      'Ulf|Ylva', // 11
      'Liv', // 12
      'Artur|Douglas', // 13
      'Tiburtius', // 14
      'Olivia|Oliver', // 15
      'Patrik|Patricia', // 16
      'Elias|Elis', // 17
      'Valdemar|Volmar', // 18
      'Olaus|Ola', // 19
      'Amalia|Amelie', // 20
      'Anneli|Annika', // 21
      'Allan|Glenn', // 22
      'Georg|Göran', // 23
      'Vega', // 24
      'Markus', // 25
      'Teresia|Terese', // 26
      'Engelbrekt', // 27
      'Ture|Tyra', // 28
      'Tyko', // 29
      'Mariana', // 30
    ],
    // May
    [
      'Valborg', // 1
      'Filip|Filippa', // 2
      'John|Jane', // 3
      'Monika|Mona', // 4
      'Gotthard|Erhard', // 5
      'Marit|Rita', // 6
      'Carina|Carita', // 7
      'Åke', // 8
      'Reidar|Reidun', // 9
      'Esbjörn|Styrbjörn', // 10
      'Märta|Märit', // 11
      'Charlotta|Lotta', // 12
      'Linnea|Linn', // 13
      'Halvard|Halvar', // 14
      'Sofia|Sonja', // 15
      'Ronald|Ronny', // 16
      'Rebecka|Ruben', // 17
      'Erik', // 18
      'Maj|Majken', // 19
      'Karolina|Carola', // 20
      'Konstantin|Conny', // 21
      'Hemming|Henning', // 22
      'Desideria|Desirée', // 23
      'Ivan|Vanja', // 24
      'Urban', // 25
      'Vilhelmina|Vilma', // 26
      'Beda|Blenda', // 27
      'Ingeborg|Borghild', // 28
      'Yvonne|Jeanette', // 29
      'Vera|Veronika', // 30
      'Petronella|Pernilla', // 31
    ],
    // June
    [
      'Gun|Gunnel', // 1
      'Rutger|Roger', // 2
      'Ingemar|Gudmar', // 3
      'Solbritt|Solveig', // 4
      'Bo', // 5
      'Gustav|Gösta', // 6
      'Robert|Robin', // 7
      'Eivor|Majvor', // 8
      'Börje|Birger', // 9
      'Svante|Boris', // 10
      'Bertil|Berthold', // 11
      'Eskil', // 12
      'Aina|Aino', // 13
      'Håkan|Hakon', // 14
      'Margit|Margot', // 15
      'Axel|Axelina', // 16
      'Torborg|Torvald', // 17
      'Björn|Bjarne', // 18
      'Germund|Görel', // 19
      'Linda', // 20
      'Alf|Alvar', // 21
      'Paulina|Paula', // 22
      'Adolf|Alice', // 23
      'Johannes Döparens dag', // 24
      'David|Salomon', // 25
      'Rakel|Lea', // 26
      'Selma|Fingal', // 27
      'Leo', // 28
      'Peter|Petra', // 29
      'Elof|Leif', // 30
    ],
    // July
    [
      'Aron|Mirjam', // 1
      'Rosa|Rosita', // 2
      'Aurora', // 3
      'Ulrika|Ulla', // 4
      'Laila|Ritva', // 5
      'Esaias|Jessika', // 6
      'Klas', // 7
      'Kjell', // 8
      'Jörgen|Örjan', // 9
      'André|Andrea', // 10
      'Eleonora|Ellinor', // 11
      'Herman|Hermine', // 12
      'Joel|Judit', // 13
      'Folke', // 14
      'Ragnhild|Ragnvald', // 15
      'Reinhold|Reine', // 16
      'Bruno', // 17
      'Fredrik|Fritz', // 18
      'Sara', // 19
      'Margareta|Greta', // 20
      'Johanna', // 21
      'Magdalena|Madeleine', // 22
      'Emma', // 23
      'Kristina|Kerstin', // 24
      'Jakob', // 25
      'Jesper', // 26
      'Marta', // 27
      'Botvid|Seved', // 28
      'Olof|Olle', // 29
      'Algot', // 30
      'Helena|Elin', // 31
    ],
    // August
    [
      'Per', // 1
      'Karin|Kajsa', // 2
      'Tage', // 3
      'Arne|Arnold', // 4
      'Ulrik|Alrik', // 5
      'Alfons|Inez', // 6
      'Dennis|Denise', // 7
      'Silvia|Sylvia', // 8
      'Roland', // 9
      'Lars', // 10
      'Susanna', // 11
      'Klara', // 12
      'Kaj', // 13
      'Uno', // 14
      'Stella|Estelle', // 15
      'Brynolf', // 16
      'Verner|Valter', // 17
      'Ellen|Lena', // 18
      'Magnus|Måns', // 19
      'Bernhard|Bernt', // 20
      'Jon', // 21
      'Henrietta|Henrika', // 22
      'Signe|Signhild', // 23
      'Bartolomeus', // 24
      'Lovisa|Louise', // 25
      'Östen', // 26
      'Rolf|Raoul', // 27
      'Fatima|Leila', // 28
      'Hans|Hampus', // 29
      'Albert|Albertina', // 30
      'Arvid|Vidar', // 31
    ],
    // September
    [
      'Samuel', // 1
      'Justus|Justina', // 2
      'Alfhild|Alva', // 3
      'Gisela', // 4
      'Adela|Heidi', // 5
      'Lilian|Lilly', // 6
      'Kevin|Roy', // 7
      'Alma|Hulda', // 8
      'Anita|Annette', // 9
      'Tord|Turid', // 10
      'Dagny|Helny', // 11
      'Åsa|Åslög', // 12
      'Sture', // 13
      'Ida', // 14
      'Sigrid|Siri', // 15
      'Dag|Daga', // 16
      'Hildegard|Magnhild', // 17
      'Orvar', // 18
      'Fredrika', // 19
      'Elise|Lisa', // 20
      'Matteus', // 21
      'Maurits|Moritz', // 22
      'Tekla|Tea', // 23
      'Gerhard|Gert', // 24
      'Tryggve', // 25
      'Enar|Einar', // 26
      'Dagmar|Rigmor', // 27
      'Lennart|Leonard', // 28
      'Mikael|Mikaela', // 29
      'Helge', // 30
    ],
    // October
    [
      'Ragna|Ragnar', // 1
      'Love|Ludvig', // 2
      'Osvald|Evald', // 3
      'Frank|Frans', // 4
      'Bror', // 5
      'Jennifer|Jenny', // 6
      'Britta|Birgitta', // 7
      'Nils', // 8
      'Inger|Ingrid', // 9
      'Harriet|Harry', // 10
      'Jarl|Erling', // 11
      'Manfred|Valfrid', // 12
      'Birgit|Berit', // 13
      'Stellan', // 14
      'Hillevi|Hedvig', // 15
      'Finn', // 16
      'Toini|Antonia', // 17
      'Lukas', // 18
      'Tor|Tore', // 19
      'Sibylla', // 20
      'Yrsa|Ursula', // 21
      'Marita|Marika', // 22
      'Sören|Severin', // 23
      'Eilert|Evert', // 24
      'Ingalill|Inga', // 25
      'Rasmus|Amanda', // 26
      'Sabina', // 27
      'Simone|Simon', // 28
      'Viola', // 29
      'Isabella|Elsa', // 30
      'Edgar|Edit', // 31
    ],
    // November
    [
      'Allhelgonadagen', // 1
      'Tobias|Tim', // 2
      'Hugo|Hubert', // 3
      'Sverker', // 4
      'Eugenia|Eugen', // 5
      'Gustav Adolf', // 6
      'Ingela|Ingegerd', // 7
      'Vendela', // 8
      'Teodora|Teodor', // 9
      'Martina|Martin', // 10
      'Mårten', // 11
      'Kurt|Konrad', // 12
      'Krister|Kristian', // 13
      'Emilia|Emil', // 14
      'Leopold', // 15
      'Viveka|Vibeke', // 16
      'Naima|Naemi', // 17
      'Moa|Lillemor', // 18
      'Lisbet|Elisabet', // 19
      'Marina|Pontus', // 20
      'Olga|Helga', // 21
      'Sissela|Cecilia', // 22
      'Klemens', // 23
      'Rune|Gudrun', // 24
      'Katja|Katarina', // 25
      'Linus', // 26
      'Asta|Astrid', // 27
      'Malte', // 28
      'Sune', // 29
      'Anders|Andreas', // 30
    ],
    // December
    [
      'Ossian|Oskar', // 1
      'Beatrice|Beata', // 2
      'Lydia|Cornelia', // 3
      'Barbro|Barbara', // 4
      'Sven', // 5
      'Niklas|Nikolaus', // 6
      'Angelika|Angela', // 7
      'Virginia', // 8
      'Anna', // 9
      'Malena|Malin', // 10
      'Daniela|Daniel', // 11
      'Alexis|Alexander', // 12
      'Lucia', // 13
      'Sixten|Sten', // 14
      'Gottfrid', // 15
      'Assar', // 16
      'Stig', // 17
      'Abraham', // 18
      'Isak', // 19
      'Moses|Israel', // 20
      'Tomas', // 21
      'Jonatan|Natanael', // 22
      'Adam', // 23
      'Eva', // 24
      'Juldagen', // 25
      'Staffan|Stefan', // 26
      'Johan|Johannes', // 27
      'Värnlösa barns dag|Benjamin', // 28
      'Natalie|Natalia', // 29
      'Set|Abel', // 30
      'Sylvester', // 31
    ],
];

/** Words in the list that name a feast rather than a person. */
const FEASTS = new Set([
  'Nyårsdagen',
  'Trettondedag jul',
  'Tjugondedag jul',
  'Kyndelsmässodagen',
  'Skottdagen',
  'Marie Bebådelsedag',
  'Johannes Döparens dag',
  'Allhelgonadagen',
  'Juldagen',
  'Värnlösa barns dag',
]);

/** The six names that join the almanac in 2027, by `MM-DD`. */
const FROM_2027: Readonly<Record<string, string>> = {
  '01-24': 'Eira',
  '06-05': 'Mio',
  '07-30': 'Vilgot',
  '10-20': 'Cassandra',
  '10-29': 'Flora',
  '12-19': 'Zackarias',
};

export interface NameDay {
  /** The names whose day it is, in the almanac's order; empty on a feast with no name. */
  names: string[];
  /** The feast the almanac prints that day, if any. */
  feast: string | null;
}

/** The name day of a calendar date (`YYYY-MM-DD`), from the almanac in force that year. */
export function nameDay(iso: string): NameDay {
  const y = Number(iso.slice(0, 4));
  const m = Number(iso.slice(5, 7));
  const d = Number(iso.slice(8, 10));
  const row = DAYS[m - 1]?.[d - 1];
  if (row === undefined) throw new RangeError(`not a calendar day: ${iso}`);
  const all = row.split('|');
  const names = all.filter((n) => !FEASTS.has(n));
  const feast = all.find((n) => FEASTS.has(n)) ?? null;
  const added = y >= 2027 ? FROM_2027[iso.slice(5, 10)] : undefined;
  if (added) names.push(added);
  return { names, feast };
}
