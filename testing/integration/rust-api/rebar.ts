import { bookableDates } from "../../../lib/rebar-rutabaga/booking";
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const PATH = "/api/services/rebar-reservations";
const at = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-t-${name}`;
const [first, second] = bookableDates();

async function put(world: World) {
  const { db, ids } = world;
  await db.query("delete from rebar_reservation");
  const row = (
    name: string,
    userId: string | null,
    seating: string,
    partySize: number,
    more: object = {},
  ) => ({
    id: at(world, name),
    userId,
    serviceDate: first,
    seating,
    partySize,
    name,
    email: `${name}@test.invalid`,
    status: "booked",
    createdAt: "2026-01-01T12:00:00.000",
    ...more,
  });
  await insert(db, "rebar_reservation", [
    row("mine", ids.member, "17:30", 6),
    row("later", ids.member, "17:30", 2, {
      serviceDate: second,
      createdAt: "2026-01-02T12:00:00.000",
    }),
    row("gone", ids.member, "20:45", 4, {
      status: "cancelled",
      email: "a@test.invalid",
    }),
    row("theirs", ids.other, "17:30", 6),
    row("guest", null, "17:30", 6),
    row("most", null, "17:30", 3),
    row("over", null, "20:45", 25, { serviceDate: second }),
  ]);
}

const rows = () => [
  {
    text: `select "userId", "serviceDate", seating, "partySize", name, email, note, status, "cancelledAt" is null as live from rebar_reservation order by email, "serviceDate", seating, status`,
  },
];

const write = (
  method: string,
  bodies: Case["bodies"],
  more: Partial<Case> = {},
): Case => ({
  endpoint: `${method} ${PATH}`,
  paths: [PATH],
  before: put,
  bodies,
  rows,
  ...more,
});

export const rebar: Domain = {
  name: "rebar",
  cases: [
    { endpoint: `GET ${PATH}`, paths: [PATH], before: put },
    write("DELETE", (world) => [
      { id: at(world, "mine") },
      { id: at(world, "theirs") },
      { id: at(world, "guest") },
      { id: at(world, "gone") },
      { id: "nothing" },
      { id: "" },
      { id: "a".repeat(41) },
      { id: 1 },
      {},
    ]),
    write("POST", () => {
      const good = {
        serviceDate: first,
        seating: "20:45",
        partySize: 2,
        name: "  Åsa 🎈 ",
        email: " New@Test.Invalid ",
      };
      return [
        good,
        { ...good, seating: "17:30", partySize: 1 },
        { ...good, seating: "17:30", partySize: 2 },
        // Already held by this address.
        {
          ...good,
          email: "a@test.invalid",
          seating: "17:30",
          serviceDate: second,
        },
        { ...good, note: "  " },
        { ...good, note: " by the window " },
        { ...good, seating: "18:00" },
        { ...good, serviceDate: "2020-01-01" },
        { ...good, serviceDate: "2020-01-05" },
        { ...good, serviceDate: "2027-13-40" },
        { ...good, partySize: 7 },
        { ...good, partySize: 1.5 },
        { ...good, name: " " },
        { ...good, email: "a..b@test.invalid" },
        { ...good, email: "a@-x.com" },
        { ...good, note: "n".repeat(501) },
        {},
      ];
    }),
  ],
};
